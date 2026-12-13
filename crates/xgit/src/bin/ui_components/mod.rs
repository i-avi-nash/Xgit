//! Small graphite controls for the native shell.
//!
//! These constructors return `Div` so callers can attach an ID, cursor, and
//! callbacks at the point where the control is used.

use gpui::{canvas, div, point, prelude::*, px, rgb, Div, PathBuilder};

use super::{text, ThemeColors};

/// Button A: a flat, lightly translucent fill with a thin border.
pub(super) fn flat_button(label: impl Into<gpui::SharedString>, c: ThemeColors) -> Div {
    div()
        .h(px(28.))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(rgb(c.button_border))
        .rounded_sm()
        .bg(c.surface(c.button_bg))
        .hover(move |style| style.bg(c.surface(c.nav_hover)))
        .child(text(label, c.text, 11.))
}

/// The sage action variant of Button A.
pub(super) fn primary_button(label: impl Into<gpui::SharedString>, c: ThemeColors) -> Div {
    div()
        .h(px(28.))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(rgb(c.nav_border_selected))
        .rounded_sm()
        .bg(c.surface(c.nav_selected))
        .hover(move |style| style.bg(c.surface(c.palette_hover)))
        .child(text(label, c.text, 11.))
}

/// A square button whose glyph stays centered on both axes.
pub(super) fn icon_button(icon: impl Into<gpui::SharedString>, c: ThemeColors) -> Div {
    div()
        .w(px(28.))
        .h(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(rgb(c.button_border))
        .rounded_sm()
        .bg(c.surface(c.button_bg))
        .hover(move |style| style.bg(c.surface(c.nav_hover)))
        .child(text(icon, c.text, 14.).font_family("Segoe UI Symbol"))
}

/// Draws the outlined Git branch mark used by the approved navigation design.
pub(super) fn branch_icon(color: u32) -> Div {
    div().w(px(16.)).h(px(16.)).child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let origin = bounds.origin;
                let mut path = PathBuilder::stroke(px(1.35));

                // Match the approved mark: one continuous trunk and a side branch
                // entering it from the upper-right node.
                path.move_to(point(origin.x + px(4.), origin.y + px(4.5)));
                path.line_to(point(origin.x + px(4.), origin.y + px(11.5)));

                path.move_to(point(origin.x + px(12.), origin.y + px(5.5)));
                path.line_to(point(origin.x + px(12.), origin.y + px(7.7)));
                path.cubic_bezier_to(
                    point(origin.x + px(12.), origin.y + px(9.9)),
                    point(origin.x + px(10.5), origin.y + px(11.)),
                    point(origin.x + px(8.), origin.y + px(11.)),
                );
                path.line_to(point(origin.x + px(4.), origin.y + px(11.)));

                // Hollow endpoints, drawn as two arcs each for crisp small circles.
                for (x, y) in [(4., 3.), (4., 13.), (12., 4.)] {
                    let center = point(origin.x + px(x), origin.y + px(y));
                    let radius = point(px(1.5), px(1.5));
                    path.move_to(point(center.x + px(1.5), center.y));
                    path.arc_to(
                        radius,
                        px(0.),
                        false,
                        true,
                        point(center.x - px(1.5), center.y),
                    );
                    path.arc_to(
                        radius,
                        px(0.),
                        false,
                        true,
                        point(center.x + px(1.5), center.y),
                    );
                }

                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            },
        )
        .w(px(16.))
        .h(px(16.)),
    )
}

pub(super) fn branch_dropdown_trigger(label: impl Into<gpui::SharedString>, c: ThemeColors) -> Div {
    div()
        .h(px(28.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .border_1()
        .border_color(rgb(c.button_border))
        .rounded_sm()
        .bg(c.surface(c.button_bg))
        .hover(move |style| style.bg(c.surface(c.nav_hover)))
        .child(branch_icon(c.text))
        .child(text(label, c.text, 11.).flex_1().min_w_0().truncate())
        .child(down_chevron(c))
}

pub(super) fn branch_menu_row(
    label: impl Into<gpui::SharedString>,
    current: bool,
    c: ThemeColors,
) -> Div {
    div()
        .w_full()
        .h(px(27.))
        .px_3()
        .flex()
        .items_center()
        .justify_between()
        .rounded_sm()
        .bg(c.surface(if current { c.nav_selected } else { c.panel }))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(branch_icon(if current { c.sage } else { c.muted }))
                .child(text(label, c.text, 11.)),
        )
        .child(if current {
            text("✓", c.sage, 11.)
        } else {
            div()
        })
}

fn down_chevron(c: ThemeColors) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let mut path = PathBuilder::stroke(px(1.5));
            path.move_to(point(bounds.origin.x + px(3.), bounds.origin.y + px(5.)));
            path.line_to(point(bounds.origin.x + px(6.), bounds.origin.y + px(8.)));
            path.line_to(point(bounds.origin.x + px(9.), bounds.origin.y + px(5.)));
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(c.muted));
            }
        },
    )
    .w(px(12.))
    .h(px(12.))
}

/// Selector trigger with fixed icon and chevron slots around a truncating label.
pub(super) fn dropdown_trigger_with_icon(
    icon: &'static str,
    label: impl Into<gpui::SharedString>,
    c: ThemeColors,
) -> Div {
    div()
        .h(px(28.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .border_1()
        .border_color(rgb(c.button_border))
        .rounded_sm()
        .bg(c.surface(c.button_bg))
        .hover(move |style| style.bg(c.surface(c.nav_hover)))
        .child(text(icon, c.text, 14.).font_family("Segoe UI Symbol"))
        .child(text(label, c.text, 11.).flex_1().min_w_0().truncate())
        .child(down_chevron(c))
}

/// A row for a popover menu. Add an ID and click handler at the call site.
pub(super) fn menu_row(label: impl Into<gpui::SharedString>, c: ThemeColors) -> Div {
    div()
        .w_full()
        .h(px(27.))
        .px_3()
        .flex()
        .items_center()
        .rounded_sm()
        .child(text(label, c.text, 11.))
}

/// Quiet heading between groups of menu rows.
pub(super) fn menu_section_label(label: impl Into<gpui::SharedString>, c: ThemeColors) -> Div {
    div()
        .w_full()
        .pt_2()
        .pb_1()
        .px_3()
        .child(text(label, c.muted, 10.))
}
