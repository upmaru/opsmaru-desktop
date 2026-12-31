//! Actions uses the same headings, virtual list and panel as Gateway requests.
use super::*;
use titlebar::{Control, Group};

impl Actions {
    pub(in crate::history) fn switch(&self, cx: &Context<History>) -> Group {
        let tab = |i: usize, id, name| {
            Control::text(id, name, &self.switch[i])
                .on(self.active == (i == 0))
                .on_press(cx.listener(move |history, _, window, cx| {
                    if let Some(actions) = &mut history.actions {
                        actions.active = i == 0;
                        actions.filter_timer = None;
                        actions.feedback = Feedback::Source;
                        window.focus(&actions.switch[i], cx);
                        cx.notify();
                    }
                }))
        };
        Group::new([
            tab(0, "show-actions", "Actions"),
            tab(1, "show-gateway", "Gateway requests"),
        ])
        .label("History")
    }

    pub(in crate::history) fn field(&self) -> Field {
        Field::new(&self.input, FILTER)
    }

    pub(in crate::history) fn handles(&self, w: &Window, cx: &App) -> Vec<FocusHandle> {
        let mut handles = vec![self.input.focus_handle(cx)];
        handles.extend(self.more.is_some().then(|| self.read.clone()));
        handles.extend((!self.shown.is_empty()).then(|| self.list.clone()));
        handles.extend(self.selected.is_some().then(|| self.copy.clone()));
        if self.input.read(cx).has_selection_focus(w, cx) {
            handles.extend(w.focused(cx));
        }
        handles
    }

    pub(in crate::history) fn focus(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }

    pub(in crate::history) fn key(
        &mut self,
        key: &Keystroke,
        w: &mut Window,
        cx: &mut Context<History>,
    ) -> bool {
        if key.key == "escape" {
            if self.selected.take().is_none() {
                if self.input.read(cx).value().is_empty() {
                    cx.emit(Ask::Go(Place::Now));
                } else {
                    self.input
                        .update(cx, |input, cx| input.set_value("", w, cx));
                    self.filter_changed(cx);
                    w.focus(&self.focus(cx), cx);
                }
            }
        } else {
            let name = key.key.as_str();
            if key.modifiers.modified()
                || !(self.list.is_focused(w)
                    || matches!(name, "up" | "down") && self.focus(cx).is_focused(w))
            {
                return false;
            }
            let Some(at) = next_row(name, &self.scroll, self.selected, self.shown.len()) else {
                return false;
            };
            self.select(at);
            w.prevent_default();
        }
        cx.notify();
        true
    }

    fn read_more(&self, cx: &mut Context<History>) -> impl IntoElement + use<> {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(theme::PAGE))
            .child("There are newer actions")
            .child(
                Action::new("read-actions", "Read again", &self.read).on_press(cx.listener(
                    |history, _, w, cx| {
                        if let Some(actions) = &mut history.actions {
                            actions.read_again(w, cx);
                            cx.notify();
                        }
                    },
                )),
            )
    }

    pub(in crate::history) fn draw(
        &mut self,
        now: fn() -> SystemTime,
        zone: TimeZone,
        w: &mut Window,
        cx: &mut Context<History>,
    ) -> Drawn {
        if self.zone != zone {
            self.zone = zone;
            self.filter(cx);
        }
        let today = today(now, &self.zone);
        let mut page = div().flex().flex_col().flex_1().min_w_0().min_h_0();
        if self.more.is_some() {
            page = page.child(self.read_more(cx));
        }
        if self.hidden_gap {
            page = page.child(
                div()
                    .id("actions-gap")
                    .role(Role::Label)
                    .aria_label(HIDDEN_GAP)
                    .flex_shrink_0()
                    .px(px(theme::PAGE))
                    .text_size(px(theme::RECORD))
                    .text_color(rgb(palette(cx).stale.text))
                    .child(HIDDEN_GAP),
            );
        }
        if self.shown.is_empty() {
            let label = if self.pending.is_some() {
                "Filtering…"
            } else if self.rows.is_empty() {
                "No actions recorded"
            } else {
                "No matching actions"
            };
            page = page.child(
                Empty::new().child(
                    div()
                        .id("no-actions")
                        .role(Role::Label)
                        .aria_label(label)
                        .child(label),
                ),
            );
        } else {
            page = page.child(self.list(today, w, cx));
        }
        let about = div()
            .id("about-actions")
            .role(Role::Label)
            .aria_label(ABOUT)
            .flex_shrink_0()
            .px(px(theme::PAGE))
            .pb(px(theme::GUTTER))
            .text_size(px(theme::RECORD))
            .text_color(rgb(palette(cx).secondary))
            .child(ABOUT);
        let details = self.selected().map(|record| self.details(record, w, cx));
        let content = div()
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(page.child(about))
            .children(details);
        self.on_copy = self.copy.is_focused(w);
        Drawn::new(content, self.announcement(w, cx))
    }

    fn announcement(&self, w: &Window, cx: &App) -> String {
        let count = self.shown.len();
        match self.feedback {
            Feedback::Source if self.more.is_some() => "There are newer actions".into(),
            Feedback::Filter if self.pending.is_none() => {
                let mut message = match count {
                    0 if self.rows.is_empty() => "0 actions · No actions recorded".into(),
                    0 => "0 actions · No matching actions".into(),
                    1 => "1 action".into(),
                    _ => format!("{count} actions"),
                };
                if self.hidden_gap {
                    message.push_str(" · ");
                    message.push_str(HIDDEN_GAP);
                }
                message
            }
            Feedback::Selection if self.focus(cx).is_focused(w) || self.list.is_focused(w) => {
                self.selected.map_or_else(String::new, |row| {
                    format!("Selected action {} of {count}", row + 1)
                })
            }
            _ => String::new(),
        }
    }

    fn list(
        &self,
        today: Option<jiff::civil::Date>,
        w: &Window,
        cx: &Context<History>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        let shown = self.shown.clone();
        let places = self.places.clone();
        let selected = self.selected;
        let zone = self.zone.clone();
        // With the panel open, keep the title legible by stacking the
        // time and the state instead of squeezing the question between them.
        let narrow = selected.is_some() && w.viewport_size().width < px(960.);
        let lines = Lines::new(
            self.places.clone(),
            selected,
            move |line, _, cx| match line {
                Line::Day(i) => {
                    heading(i, days::name(places.days()[i].date, today), cx).into_any_element()
                }
                Line::Row(i) => {
                    let record = &shown[i].record;
                    let id = record.asked.id.clone();
                    let view = view.clone();
                    record
                        .row(i, shown.len(), selected == Some(i), &zone, narrow, cx)
                        .on_click(move |_, w, cx| {
                            let _ = view.update(cx, |history, cx| {
                                if let Some(actions) = &mut history.actions
                                    && actions.active
                                    && let Some(at) = actions.position(&id)
                                {
                                    w.focus(&actions.list, cx);
                                    actions.select(at);
                                    cx.notify();
                                }
                            });
                        })
                        .into_any_element()
                }
            },
        );
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .m(px(EDGE))
            .child(
                div()
                    .id("actions")
                    .role(Role::ListBox)
                    .aria_label("Actions")
                    .track_focus(&self.list)
                    .size_full()
                    .px(px(LIST - EDGE))
                    .pb(px(theme::GUTTER))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(lines),
            )
            .children(theme::focus_ring(&self.list, w, cx))
    }

    fn details(
        &self,
        record: &Record,
        window: &Window,
        cx: &mut Context<History>,
    ) -> impl IntoElement + use<> {
        let copy = Action::new("copy-action", "Copy record", &self.copy)
            .icon(icons::COPY)
            .on_press(cx.listener(|history, _, _, cx| {
                if let Some(record) = history
                    .actions
                    .as_ref()
                    .filter(|a| a.active)
                    .and_then(Self::selected)
                {
                    let mut lines = vec![record.summary(), format!("Asked: {}", record.asked.at)];
                    lines.extend(
                        record
                            .facts()
                            .into_iter()
                            .map(|(key, value)| format!("{key}: {value}")),
                    );
                    cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
                }
            }));
        let p = palette(cx);
        let (meaning, word) = record.outcome.state();
        let start = self.zone.to_datetime(record.asked.at);
        let end = self.zone.to_datetime(record.ended);
        let dates = start.date() != end.date();
        let step = |id: &'static str, icon, color, text: String, at: jiff::civil::DateTime| {
            let format = if dates {
                "%-d %B %Y, %-H:%M:%S"
            } else {
                "%-H:%M:%S"
            };
            let when = at.strftime(format).to_string();
            let time = div()
                .text_color(rgb(p.secondary))
                .text_size(px(theme::SMALL))
                .child(when.clone());
            let label = format!("{text} · {when}");
            let words = div().flex_1().min_w_0().child(text);
            div()
                .id(id)
                .role(Role::Label)
                .aria_label(label)
                .flex()
                .items_start()
                .gap(px(10.))
                .child(Icon::new(icon).size(px(16.)).text_color(rgb(color)))
                .map(|line| {
                    if dates {
                        line.child(words.child(time))
                    } else {
                        line.child(words).child(time)
                    }
                })
        };
        let asked = format!("{} asked", agent_name(record.asked.agent));
        let steps = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .flex_shrink_0()
            .child(step("action-asked", icons::ASK, p.text, asked, start))
            .child(step(
                "action-answer",
                meaning.icon(),
                meaning.tone(p).text,
                record.outcome.answer().into(),
                end,
            ));
        let facts = record.facts().into_iter().map(|(name, value)| {
            let field = Fact::new(name, value);
            if name == "Record" {
                field.record()
            } else {
                field
            }
        });
        DetailsPanel::new(record.asked.title.clone(), &self.beside)
            .state(StateLabel::new(meaning, word))
            .child(steps)
            .child(FactList::new(facts))
            .button(
                div()
                    .relative()
                    .child(copy)
                    .when(self.copy.is_focused(window) && !self.on_copy, |s| {
                        s.child(bring_into_view(&self.beside))
                    }),
            )
    }
}

impl Record {
    fn row(
        &self,
        index: usize,
        count: usize,
        selected: bool,
        zone: &TimeZone,
        narrow: bool,
        cx: &App,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let p = palette(cx);
        let quiet = if selected { p.text } else { p.secondary };
        let time = zone.to_datetime(self.ended).strftime("%-H:%M").to_string();
        let (meaning, word) = self.outcome.state();
        let line = self.line();
        let clock = || {
            div()
                .flex_shrink_0()
                .w(px(38.))
                .text_size(px(theme::SMALL))
                .line_height(px(16.))
                .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(quiet))
                .child(time.clone())
        };
        div()
            .id(("action-row", index))
            .debug_selector(|| format!("action-row-{index}"))
            .role(Role::ListBoxOption)
            .aria_label(format!("{time} · {} · {line} · {word}", self.asked.title))
            .aria_selected(selected)
            .aria_position_in_set(index + 1)
            .aria_size_of_set(count)
            .when(selected, |s| s.aria_active_descendant())
            .flex()
            .items_center()
            .size_full()
            .gap(px(10.))
            .px(px(10.))
            .rounded(px(10.))
            .cursor_default()
            .map(|s| {
                if selected {
                    s.bg(rgb(p.selection))
                } else {
                    s.hover(|s| s.bg(rgb(p.hover)))
                }
            })
            .when(selected && theme::material(cx) == Material::Contrast, |s| {
                s.border_1().border_color(rgb(p.text))
            })
            .when(!narrow, |s| s.child(clock()))
            .when(!narrow || self.gap, |s| {
                s.child(
                    Icon::new(if self.gap {
                        icons::WARNING
                    } else {
                        icons::AGENT
                    })
                    .size(px(16.)),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::CONTROL))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.asked.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(theme::RECORD))
                            .line_height(px(18.))
                            .text_color(rgb(quiet))
                            .child(line),
                    ),
            )
            .map(|s| {
                let state = StateLabel::new(meaning, word);
                if narrow {
                    s.child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .items_end()
                            .child(clock())
                            .child(state),
                    )
                } else {
                    s.child(state)
                }
            })
    }
}
