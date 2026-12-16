use super::*;
use gpui_kit::{ScrollStrategy, UniformListScrollHandle, uniform_list};
use observation::Access;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

type Rows = Arc<[(String, String)]>;

#[derive(Default)]
pub(super) struct History {
    data: Access,
    query: String,
    selected: Option<String>,
    indices: Arc<[usize]>,
    pending: Option<Arc<AtomicBool>>,
    scroll: UniformListScrollHandle,
}

fn filter(rows: &Rows, query: &str, cancelled: &AtomicBool) -> Option<Vec<usize>> {
    let needle = query.to_lowercase();
    let mut matches = Vec::new();
    for (i, (_, line)) in rows.iter().enumerate() {
        if cancelled.load(Ordering::Relaxed) {
            return None;
        }
        if needle.is_empty() || line.to_lowercase().contains(&needle) {
            matches.push(i);
        }
    }
    Some(matches)
}

impl Drop for History {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl History {
    pub(super) fn empty(&self) -> bool {
        self.data.label.is_empty()
    }
    fn cancel(&mut self) {
        if let Some(ticket) = self.pending.take() {
            ticket.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn update(&mut self, data: Option<Access>, cx: &mut Context<Workspace>) {
        let Some(data) = data else {
            *self = Self::default();
            return;
        };
        let changed = !Arc::ptr_eq(&self.data.rows, &data.rows);
        self.data = data;
        if changed {
            self.indices = Arc::default();
            self.search(cx);
        }
    }

    fn search(&mut self, cx: &mut Context<Workspace>) {
        self.cancel();
        let ticket = Arc::new(AtomicBool::new(false));
        self.pending = Some(ticket.clone());
        let rows = self.data.rows.clone();
        let query = self.query.clone();
        let cancel = ticket.clone();
        let job = cx.background_spawn(async move { filter(&rows, &query, &cancel) });
        cx.spawn(async move |view, cx| {
            if let Some(indices) = job.await {
                let _ = view.update(cx, |view, cx| {
                    if view.history.finish(&ticket, indices) {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn finish(&mut self, ticket: &Arc<AtomicBool>, indices: Vec<usize>) -> bool {
        if !self
            .pending
            .as_ref()
            .is_some_and(|t| Arc::ptr_eq(t, ticket))
        {
            return false;
        }
        self.pending = None;
        self.indices = indices.into();
        if let Some(i) = self.position() {
            self.scroll.scroll_to_item(i, ScrollStrategy::Top);
        } else {
            self.selected = None;
        }
        true
    }

    fn position(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.indices
            .iter()
            .position(|&i| &self.data.rows[i].0 == selected)
    }

    pub(super) fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Workspace>) -> bool {
        let key = &event.keystroke;
        match key.key.as_str() {
            "escape" if !self.query.is_empty() => self.query.clear(),
            "backspace" => {
                self.query.pop();
            }
            "up" | "down" => {
                if self.indices.is_empty() {
                    return true;
                }
                let index = match self.position() {
                    None => 0,
                    Some(i) if key.key == "up" => i.saturating_sub(1),
                    Some(i) => (i + 1).min(self.indices.len() - 1),
                };
                self.selected = Some(self.data.rows[self.indices[index]].0.clone());
                self.scroll.scroll_to_item(index, ScrollStrategy::Center);
                cx.notify();
                return true;
            }
            _ if !key.modifiers.platform && !key.modifiers.control => {
                let Some(text) = key
                    .key_char
                    .as_deref()
                    .filter(|s| !s.chars().any(char::is_control))
                else {
                    return false;
                };
                if self.query.len() < 256 {
                    self.query.push_str(text);
                }
            }
            _ => return false,
        }
        self.search(cx);
        true
    }

    pub(super) fn panel(&self, cx: &mut Context<Workspace>) -> impl IntoElement + use<> {
        let p = palette(cx);
        let mono = gpui_kit::component::Theme::global(cx)
            .mono_font_family
            .clone();
        let rows = self.data.rows.clone();
        let indices = self.indices.clone();
        let selected = self.selected.clone();
        let label = if self.data.label.is_empty() {
            "Checking local history"
        } else {
            self.data.label
        };
        let summary = if self.pending.is_some() {
            format!("{label} · Filtering…")
        } else {
            format!(
                "{label} · {} {}",
                indices.len(),
                if indices.len() == 1 {
                    "request"
                } else {
                    "requests"
                }
            )
        };
        let search = if self.query.is_empty() {
            "Type to filter requests".to_owned()
        } else {
            format!("Filter · {}", self.query)
        };
        let view = cx.entity().downgrade();
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .p_8()
            .gap_3()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Access history"),
            )
            .child(
                div()
                    .id("history-status")
                    .role(Role::Status)
                    .aria_label(summary.clone())
                    .child(summary),
            )
            .child(
                div()
                    .id("filter")
                    .role(Role::Group)
                    .aria_label(search.clone())
                    .bg(rgb(p.sidebar))
                    .rounded_md()
                    .p_3()
                    .child(search),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(p.secondary))
                    .child("↑ ↓ Select request    ·    Esc Clear filter or return to overview"),
            )
            .child(
                uniform_list("access-rows", indices.len(), move |range, _, _| {
                    range
                        .map(|i| {
                            let (id, line) = &rows[indices[i]];
                            let active = selected.as_ref() == Some(id);
                            let id = id.clone();
                            let weak = view.clone();
                            div()
                                .id(gpui_kit::SharedString::from(id.clone()))
                                .role(Role::ListBoxOption)
                                .aria_selected(active)
                                .aria_label(line.clone())
                                .h(px(34.))
                                .font_family(mono.clone())
                                .text_size(px(theme::RECORD))
                                .px_2()
                                .flex()
                                .items_center()
                                .bg(rgb(if active {
                                    p.selection
                                } else if i % 2 == 0 {
                                    p.canvas
                                } else {
                                    p.surface
                                }))
                                .cursor_pointer()
                                .child(div().truncate().child(line.clone()))
                                .on_click(move |_, _, cx| {
                                    let _ = weak.update(cx, |view, cx| {
                                        view.history.selected = Some(id.clone());
                                        cx.notify();
                                    });
                                })
                        })
                        .collect()
                })
                .track_scroll(&self.scroll)
                .flex_1(),
            )
    }
}

#[test]
fn selection_follows_identity_and_cancelled_search_cannot_publish() {
    let mut h = History::default();
    h.data.rows = vec![
        ("a".into(), "GET /a".into()),
        ("b".into(), "POST /b".into()),
    ]
    .into();
    h.selected = Some("b".into());
    let old = Arc::new(AtomicBool::new(false));
    h.pending = Some(old.clone());
    let hits = filter(&h.data.rows, "post", &old).unwrap();
    assert_eq!(hits, [1]);
    h.cancel();
    assert!(filter(&h.data.rows, "", &old).is_none());
    let current = Arc::new(AtomicBool::new(false));
    h.pending = Some(current.clone());
    assert!(!h.finish(&old, vec![0]));
    assert!(h.finish(&current, hits));
    assert_eq!(h.position(), Some(0));
    h = History::default();
    assert!(!h.finish(&current, vec![1]));
    assert!(h.indices.is_empty());
}
