//! Minimal native shell for Phase 01.3. Run with `--features shell --bin xgit-shell`.
use gpui::{
    div, prelude::*, px, rgb, size, App, Application, Bounds, Context, Render, Window,
    WindowBounds, WindowOptions,
};

struct Shell;

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(0x151b26))
            .text_color(rgb(0xe5e9f0))
            .flex()
            .flex_col()
            .p_6()
            .gap_4()
            .child(div().text_size(px(28.)).child("Xgit"))
            .child(div().text_size(px(16.)).child("No repository is open"))
            .child(div().text_size(px(14.)).text_color(rgb(0x9aa8bb)).child("Open a folder to inspect its Git status. Repository mutations and network access are not enabled in this shell."))
            .child(div().mt_auto().text_size(px(13.)).text_color(rgb(0x7f8ea3)).child("Ctrl+P — command palette (coming next)"))
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1000.), px(680.)), cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(|_| Shell),
            )
            .expect("open Xgit shell");
        window
            .update(cx, |_, window, _| window.activate_window())
            .expect("activate Xgit shell");
    });
}
