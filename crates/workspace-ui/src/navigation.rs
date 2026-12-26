use super::*;
use gpui_kit::{
    App, ElementId, WeakEntity,
    assets::IconName,
    component::{
        Collapsible, FocusableExt, Icon,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        sidebar::{Sidebar, SidebarItem},
        tooltip::Tooltip,
    },
};

/// Omacus folds its sidebar to icons in a window narrower than this.
const FOLD: f32 = 640.;
const FOLDED: f32 = 56.;
/// Around a folded page, so that its outline and the focus ring both show.
const RING: f32 = 4.;

// Use Kit buttons in the fixed sidebar so each page keeps a stable focus
// handle, including when returning from the history filter.
#[derive(Clone)]
struct Pages {
    view: WeakEntity<Workspace>,
    list: Vec<(Page, FocusHandle)>,
    open: Page,
    titled: bool,
    folded: bool,
}

impl Collapsible for Pages {
    fn collapsed(self, _: bool) -> Self {
        self
    }
    fn is_collapsed(&self) -> bool {
        false
    }
}

impl SidebarItem for Pages {
    fn render(self, id: impl Into<ElementId>, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let sidebar = theme::sidebar(cx);
        let folded = self.folded;
        let pages = self.list.iter().map(|(page, focus)| {
            let page = *page;
            let label = super::label(page);
            let icon = match page {
                Page::Overview => IconName::LayoutDashboard,
                Page::Instances => IconName::Boxes,
                Page::Connection => IconName::Globe,
                Page::History => IconName::RotateCcwClock,
                Page::Now => IconName::Activity,
            };
            let view = self.view.clone();
            let selected = self.open == page;
            let color = if selected { p.text } else { sidebar.label };
            // The open page keeps its full fill under the pointer.
            let hover = if selected {
                sidebar.open
            } else {
                sidebar.hover
            };
            let style = ButtonCustomVariant::new(cx)
                .foreground(rgb(color).into())
                .hover(hover.into())
                .active(sidebar.open.into());
            let button = Button::new(label)
                .track_focus(focus)
                .focus_ring(false)
                .custom(style)
                .h(px(theme::ROW))
                .rounded(px(theme::CONTROL_RADIUS))
                .when(selected, |b| {
                    b.bg(sidebar.open).font_weight(FontWeight::SEMIBOLD)
                })
                .icon(Icon::new(icon).text_color(rgb(p.text)))
                .toggled(selected)
                .on_click(move |_, w, cx| {
                    let _ = view.update(cx, |view, cx| view.select(page, w, cx));
                });
            // Without its label the open page needs more than a light fill.
            let button = if folded {
                button
                    .w(px(theme::ROW))
                    .accessibility_label(label)
                    .when(selected, |b| b.border_1().border_color(rgb(sidebar.label)))
            } else {
                button.w_full().label(label).child(div().flex_1())
            };
            div()
                .id(label)
                .relative()
                .debug_selector(|| label.to_owned())
                .when(folded, |row| row.p(px(RING)).tooltip(tip(label)))
                .child(button)
                .children(theme::focus_ring(focus, w, cx))
        });
        div()
            .id(id)
            .role(Role::Navigation)
            .aria_label("Workspace")
            .flex()
            .flex_col()
            .gap_1()
            .when(folded, |list| list.items_center().gap_0())
            .when(self.titled, |list| {
                list.child(
                    div()
                        .px_3()
                        .pb_1()
                        .text_size(px(theme::SMALL))
                        .text_color(rgb(sidebar.label))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Workspace"),
                )
            })
            .children(pages)
    }
}

/// GPUI shows this without a fade. Kit's own tooltip for buttons moves.
fn tip(
    text: impl Into<gpui_kit::SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView {
    let text = text.into();
    move |w, cx| {
        let text = text.clone();
        Tooltip::element(move |_, _| {
            div()
                .debug_selector(|| format!("tip: {text}"))
                .child(text.clone())
        })
        .build(w, cx)
    }
}

/// The computer at the bottom of the sidebar and its one state.
struct Device {
    name: &'static str,
    icon: IconName,
    state: &'static str,
    /// What assistive technology reads.
    label: String,
    tone: panel::Tone,
    state_icon: IconName,
}

impl Workspace {
    fn device(&self, status: &panel::Status, p: Palette) -> Device {
        if self.observation.product() == Product::Omacus {
            let situation = omacus::Situation::of(&self.observation);
            let (tone, state_icon) = situation.look(p);
            let (name, state) = ("This computer", situation.word());
            return Device {
                name,
                icon: IconName::Monitor,
                state,
                label: format!("{name}, {state}"),
                tone,
                state_icon,
            };
        }
        let (name, icon) = if cfg!(target_os = "macos") {
            ("This Mac", IconName::Laptop)
        } else {
            ("This device", IconName::Monitor)
        };
        Device {
            name,
            icon,
            state: status.connection,
            label: format!("{name} · {}", status.connection),
            tone: status.tone,
            state_icon: status.icon,
        }
    }

    pub(super) fn navigation(
        &self,
        status: &panel::Status,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let p = palette(cx);
        let sidebar = theme::sidebar(cx);
        let product = self.observation.product();
        let device = self.device(status, p);
        let folded = product == Product::Omacus && window.viewport_size().width < px(FOLD);
        let pages = Pages {
            view: cx.weak_entity(),
            list: self
                .pages()
                .into_iter()
                .map(|page| (page, self.focus(page).clone()))
                .collect(),
            open: self.page,
            // It would only name Now.
            titled: product == Product::Macus,
            folded,
        };
        // Only the icon takes the status color. The label has to stay ink on
        // glass.
        let state_icon = div().debug_selector(|| "device-status-icon".into()).child(
            Icon::new(device.state_icon)
                .size(px(14.))
                .text_color(rgb(device.tone.on_sidebar(p, &sidebar))),
        );
        let footer = div()
            .id("local-device")
            .debug_selector(|| "local-device".into())
            .role(Role::Group)
            .aria_label(device.label.clone())
            .py_3()
            .flex()
            .items_center()
            .text_color(rgb(sidebar.label));
        let side = div()
            .debug_selector(|| "workspace-sidebar".into())
            .flex_shrink_0()
            .h_full();
        if folded {
            return side
                .w(px(FOLDED))
                .flex()
                .flex_col()
                .items_center()
                .bg(sidebar.fill)
                .border_r_1()
                // As wide as the border, so that what is centered starts on a
                // whole pixel.
                .pl(px(1.))
                .border_color(rgb(p.divider))
                .child(
                    div()
                        .id("product")
                        .debug_selector(|| "sidebar-brand".into())
                        .role(Role::Heading)
                        .aria_label(name(product))
                        .tooltip(tip(name(product)))
                        .flex_shrink_0()
                        .pt_6()
                        .pb_6()
                        .child(mark::mark()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(pages.render("pages", window, cx)),
                )
                .child(
                    footer
                        .flex_col()
                        .flex_shrink_0()
                        .gap_2()
                        .pb_6()
                        .tooltip(tip(device.label))
                        .child(Icon::new(device.icon))
                        .child(state_icon),
                )
                .into_any_element();
        }
        let brand = div()
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .py_3()
            .child(mark::mark())
            .child(
                div()
                    .id("product")
                    .role(Role::Heading)
                    .aria_label(name(product))
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name(product)),
            );
        // Start below the native window buttons, which lie over the sidebar.
        // Kit already pads its header by 12 px.
        let clearance = if cfg!(target_os = "macos") && !self.embedded {
            theme::HEADER - 12.
        } else {
            0.
        };
        side.w(px(theme::SIDEBAR))
            .child(
                Sidebar::new("workspace")
                    .collapsible(false)
                    .w(px(theme::SIDEBAR))
                    .bg(sidebar.fill)
                    .border_color(rgb(p.divider))
                    .header(
                        div()
                            .pt(px(clearance))
                            .child(div().debug_selector(|| "sidebar-brand".into()).child(brand)),
                    )
                    .child(pages)
                    .footer(
                        footer
                            .w_full()
                            .px_3()
                            .gap_3()
                            .child(Icon::new(device.icon))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div().font_weight(FontWeight::SEMIBOLD).child(device.name),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1()
                                            .items_center()
                                            .text_sm()
                                            .child(state_icon)
                                            .child(device.state),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "navigation_tests.rs"]
mod tests;
