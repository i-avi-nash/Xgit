//! Synthetic Windows UI feasibility surface. GPUI 0.2.2 was published from
//! zed-industries/zed revision 69e2130295c2649963eb639fc70b4f2ee8ea1624.
//! Run with --features ui-feasibility --bin xgit-ui-feasibility.
use gpui::{
    actions, canvas, div, point, prelude::*, px, rgb, size, uniform_list, App, Application, Bounds,
    ClipboardItem, Context, FocusHandle, Focusable, Half, KeyBinding, ScrollStrategy,
    UniformListScrollHandle, Window, WindowBounds, WindowOptions,
};
use std::ops::Range;
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

const ROWS: usize = 100_000;
const DIFF_LINES: usize = 100_000;
fn diff_text(line: usize) -> (String, String) {
    (
        format!(
            "{:>6}  {}  let value_{line} = \"café\";",
            line + 1,
            if line.is_multiple_of(7) { "−" } else { " " }
        ),
        format!(
            "{:>6}  {}  let value_{line} = \"日本語 🚀\";",
            line + 1,
            if line.is_multiple_of(7) { "+" } else { " " }
        ),
    )
}
actions!(
    feasibility,
    [Previous, Next, First, Last, CopySelection, DumpCounters]
);

struct History {
    selection: usize,
    diff_selection: usize,
    copy_diff: bool,
    focus: FocusHandle,
    history_scroll: UniformListScrollHandle,
    diff_scroll: UniformListScrollHandle,
    rendered_history: Rc<Cell<usize>>,
    rendered_diff: Rc<Cell<usize>>,
    last_render: Instant,
    renders: usize,
}

impl Focusable for History {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl History {
    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selection = index.min(ROWS - 1);
        self.copy_diff = false;
        self.history_scroll
            .scroll_to_item(self.selection, ScrollStrategy::Center);
        cx.notify();
    }
    fn previous(&mut self, _: &Previous, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.selection.saturating_sub(1), cx);
    }
    fn next(&mut self, _: &Next, _: &mut Window, cx: &mut Context<Self>) {
        self.select((self.selection + 1).min(ROWS - 1), cx);
    }
    fn first(&mut self, _: &First, _: &mut Window, cx: &mut Context<Self>) {
        self.select(0, cx);
    }
    fn last(&mut self, _: &Last, _: &mut Window, cx: &mut Context<Self>) {
        self.select(ROWS - 1, cx);
    }
    fn copy(&mut self, _: &CopySelection, _: &mut Window, cx: &mut Context<Self>) {
        let text = if self.copy_diff {
            let (old, new) = diff_text(self.diff_selection);
            format!("{old}\t{new}")
        } else {
            format!(
                "{:08x}\tSynthetic commit {} — café 日本語 🚀",
                self.selection, self.selection
            )
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
    fn dump(&mut self, _: &DumpCounters, _: &mut Window, _: &mut Context<Self>) {
        eprintln!("ui-observation renders={} previous_history_items={} previous_diff_items={} selected={} (counts are diagnostic, not frame timings)",
            self.renders, self.rendered_history.get(), self.rendered_diff.get(), self.selection);
    }
}

impl Render for History {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let gap = now.duration_since(self.last_render);
        self.last_render = now;
        self.renders += 1;
        if self.renders.is_multiple_of(120) {
            eprintln!(
                "ui-observation renders={} gap_ms={:.3} previous_history_items={} previous_diff_items={} (render-entry gap, not presentation/frame time)",
                self.renders, gap.as_secs_f64() * 1000.0,
                self.rendered_history.get(), self.rendered_diff.get()
            );
        }
        if std::env::var_os("XGIT_UI_TRACE").is_some() {
            eprintln!(
                "render-entry,{},{:.6},{},{}",
                self.renders,
                gap.as_secs_f64() * 1000.,
                self.rendered_history.get(),
                self.rendered_diff.get()
            );
        }
        let selected = self.selection;
        let entity = cx.entity();
        let diff_entity = cx.entity();
        let diff_selected = self.diff_selection;
        let history_count = self.rendered_history.clone();
        let diff_count = self.rendered_diff.clone();
        div()
            .size_full().bg(rgb(0x151b26)).text_color(rgb(0xe5e9f0))
            .flex().flex_col()
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::previous))
            .on_action(cx.listener(Self::next))
            .on_action(cx.listener(Self::first))
            .on_action(cx.listener(Self::last))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::dump))
            .child(div().px_3().py_2().child(format!(
                "Xgit GPUI 0.2.2 • {ROWS} synthetic commits • selected {selected} • ↑/↓ Home/End Ctrl+C • Ctrl+Shift+M counters • click/scroll"
            )))
            .child(div().flex().flex_1().min_h_0()
                .child(uniform_list("history", ROWS, cx.processor(move |_, range: Range<usize>, _, _| {
                    history_count.set(range.len());
                    range.map(|index| {
                        // The outgoing lane joins the next row's incoming lane.
                        // No backing widget array is allocated.
                        let incoming = index % 4;
                        let outgoing = (index + 1) % 4;
                        let entity = entity.clone();
                        div().id(index).h(px(28.)).flex().items_center().px_2()
                            .bg(rgb(if index == selected { 0x34506a } else if index % 2 == 0 { 0x1c2532 } else { 0x202b39 }))
                            .cursor_pointer()
                            .on_click(move |_, _, cx| entity.update(cx, |view, cx| view.select(index, cx)))
                            .child(canvas(|_, _, _| (), move |bounds, _, window, _| {
                                let x = bounds.origin.x + px(12. + incoming as f32 * 14.);
                                let next_x = bounds.origin.x + px(12. + outgoing as f32 * 14.);
                                let top = bounds.origin.y;
                                let middle = top + bounds.size.height.half();
                                let bottom = top + bounds.size.height;
                                let mut edge = gpui::PathBuilder::stroke(px(2.));
                                edge.move_to(point(x, top));
                                edge.line_to(point(x, middle));
                                edge.line_to(point(next_x, bottom));
                                if index % 17 == 0 {
                                    edge.move_to(point(x + px(14.), top));
                                    edge.line_to(point(x, middle));
                                }
                                if let Ok(path) = edge.build() { window.paint_path(path, rgb(0x8dc3ec)); }
                            }).w(px(80.)).h(px(28.)))
                            .child(format!("●  {:08x}   Commit {index} — café 日本語 🚀", index))
                    }).collect::<Vec<_>>()
                })).track_scroll(self.history_scroll.clone()).flex_1().h_full())
                .child(div().w(px(1.)).h_full().bg(rgb(0x52627a)))
                .child(uniform_list("diff", DIFF_LINES, cx.processor(move |_, range: Range<usize>, _, _| {
                    diff_count.set(range.len());
                    range.map(|line| {
                        let (old, new) = diff_text(line);
                        let entity = diff_entity.clone();
                        div().id(line).h(px(28.)).flex().items_center().cursor_pointer()
                            .bg(rgb(if line == diff_selected { 0x34506a } else if line % 2 == 0 { 0x1c2532 } else { 0x202b39 }))
                            .on_click(move |_, _, cx| entity.update(cx, |view, cx| {
                                view.diff_selection = line;
                                view.copy_diff = true;
                                cx.notify();
                            }))
                            .child(div().w_1_2().px_2().child(old))
                            .child(div().w_1_2().px_2().child(new))
                    }).collect::<Vec<_>>()
                })).track_scroll(self.diff_scroll.clone()).flex_1().h_full())
            )
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("up", Previous, None),
            KeyBinding::new("down", Next, None),
            KeyBinding::new("home", First, None),
            KeyBinding::new("end", Last, None),
            KeyBinding::new("ctrl-c", CopySelection, None),
            KeyBinding::new("ctrl-shift-m", DumpCounters, None),
        ]);
        let bounds = Bounds::centered(None, size(px(1440.), px(850.)), cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| {
                    cx.new(|cx| History {
                        selection: 0,
                        diff_selection: 0,
                        copy_diff: false,
                        focus: cx.focus_handle(),
                        history_scroll: UniformListScrollHandle::new(),
                        diff_scroll: UniformListScrollHandle::new(),
                        rendered_history: Rc::new(Cell::new(0)),
                        rendered_diff: Rc::new(Cell::new(0)),
                        last_render: Instant::now() - Duration::from_millis(1),
                        renders: 0,
                    })
                },
            )
            .expect("open feasibility window");
        window
            .update(cx, |view, window, cx| window.focus(&view.focus_handle(cx)))
            .expect("focus window");
        cx.activate(true);
    });
}
