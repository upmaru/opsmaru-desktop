use super::*;
use gpui_kit::{
    App, ElementId, WeakEntity,
    assets::IconName,
    component::{
        Collapsible, Icon,
        button::{Button, ButtonCustomVariant, ButtonVariants},
        sidebar::{Sidebar, SidebarItem},
    },
};

// Use Kit buttons in the fixed sidebar so each page keeps a stable focus
// handle, including when returning from the history filter.
#[derive(Clone)]
struct Pages(WeakEntity<Workspace>);

impl Collapsible for Pages {
    fn collapsed(self, _: bool) -> Self {
        self
    }
    fn is_collapsed(&self) -> bool {
        false
    }
}

impl SidebarItem for Pages {
    fn render(self, id: impl Into<ElementId>, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let sidebar = theme::sidebar(cx);
        let view = self.0.upgrade().expect("sidebar belongs to the workspace");
        let workspace = view.read(cx);
        let icons = [
            IconName::LayoutDashboard,
            IconName::Globe,
            IconName::RotateCcwClock,
        ];
        let pages = TABS
            .into_iter()
            .zip(icons)
            .take(workspace.page_count())
            .enumerate()
            .map(|(index, (label, icon))| {
                let view = self.0.clone();
                let selected = workspace.page == index;
                let color = if selected { p.text } else { sidebar.label };
                let style = ButtonCustomVariant::new(cx)
                    .foreground(rgb(color).into())
                    .hover(rgb(p.surface).into())
                    .active(rgb(p.selection).into());
                div()
                    .relative()
                    .debug_selector(|| label.to_owned())
                    .child(
                        Button::new(label)
                            .track_focus(&workspace.focus[index])
                            .custom(style)
                            .w_full()
                            .h(px(theme::ROW))
                            .rounded(px(theme::CONTROL_RADIUS))
                            .when(selected, |b| b.bg(rgb(p.selection)))
                            .icon(Icon::new(icon).text_color(rgb(p.text)))
                            .label(label)
                            .child(div().flex_1())
                            .toggled(selected)
                            .on_click(move |_, w, cx| {
                                let _ = view.update(cx, |view, cx| view.select(index, w, cx));
                            }),
                    )
                    .when(selected, |row| {
                        row.child(
                            div()
                                .absolute()
                                .left_0()
                                .top_2()
                                .bottom_2()
                                .w(px(3.))
                                .rounded_full()
                                .bg(rgb(p.text)),
                        )
                    })
            });
        div()
            .id(id)
            .role(Role::Navigation)
            .aria_label("Workspace")
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .px_3()
                    .pb_1()
                    .text_size(px(theme::SMALL))
                    .text_color(rgb(sidebar.label))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Workspace"),
            )
            .children(pages)
    }
}

impl Workspace {
    pub(super) fn navigation(
        &self,
        status: &panel::Status,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = palette(cx);
        let sidebar = theme::sidebar(cx);
        let product = self.observation.product();
        let (device, device_icon) = if cfg!(target_os = "macos") {
            ("This Mac", IconName::Laptop)
        } else {
            ("This device", IconName::Monitor)
        };
        let brand = div()
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .py_3()
            .child(
                div()
                    .size_7()
                    .rounded(px(theme::CARD_RADIUS))
                    .bg(rgb(p.action))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(p.on_action))
                    .font_weight(FontWeight::BOLD)
                    .child(if product == Product::Macus { "M" } else { "O" }),
            )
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
        div()
            .debug_selector(|| "workspace-sidebar".into())
            .flex_shrink_0()
            .w(px(theme::SIDEBAR))
            .h_full()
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
                    .child(Pages(cx.weak_entity()))
                    .footer(
                        div()
                            .id("local-device")
                            .w_full()
                            .debug_selector(|| "local-device".into())
                            .role(Role::Group)
                            .aria_label(format!("{} · {}", device, status.connection))
                            .px_3()
                            .py_3()
                            .flex()
                            .gap_3()
                            .items_center()
                            .text_color(rgb(sidebar.label))
                            .child(Icon::new(device_icon))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(device))
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1()
                                            .items_center()
                                            .text_sm()
                                            .child(
                                                // Only the icon takes the status color. The
                                                // label has to stay ink on glass.
                                                div()
                                                    .debug_selector(|| "device-status-icon".into())
                                                    .child(
                                                        Icon::new(status.icon)
                                                            .size(px(14.))
                                                            .text_color(rgb(
                                                                status.sidebar_icon(p, &sidebar)
                                                            )),
                                                    ),
                                            )
                                            .child(status.connection),
                                    ),
                            ),
                    ),
            )
    }
}
