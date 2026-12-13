//! Single-line GPUI input adapted from the repository IME feasibility probe.
//! Copyright Zed Industries, Inc.; Apache-2.0.
use gpui::{
    actions, div, fill, point, prelude::*, px, relative, rgba, size, App, Bounds, ClipboardItem,
    ContentMask, Context, CursorStyle, ElementId, ElementInputHandler, Entity, EntityInputHandler,
    FocusHandle, Focusable, GlobalElementId, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, Style, TextAlign, TextRun,
    UTF16Selection, UnderlineStyle, Window, WrappedLine,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

fn utf16_offset_in(text: &str, units: usize) -> usize {
    let mut consumed = 0;
    for (byte, ch) in text.char_indices() {
        if consumed + ch.len_utf16() > units {
            return byte;
        }
        consumed += ch.len_utf16();
    }
    text.len()
}

fn composition_selection(start: usize, inserted: &str, relative: Range<usize>) -> Range<usize> {
    start + utf16_offset_in(inserted, relative.start)
        ..start + utf16_offset_in(inserted, relative.end)
}

fn next_hard_line_start(content: &str, start: usize, line_len: usize) -> usize {
    let end = start + line_len;
    end + usize::from(content.as_bytes().get(end) == Some(&b'\n'))
}

fn prefer_next_visual_row(position: Point<Pixels>, next: Point<Pixels>) -> Point<Pixels> {
    if next.y > position.y {
        point(px(0.), next.y)
    } else {
        position
    }
}

fn cursor_follow_scroll(
    current: Pixels,
    cursor_y: Pixels,
    viewport_height: Pixels,
    content_height: Pixels,
) -> Pixels {
    let scroll = if cursor_y < current {
        cursor_y
    } else if cursor_y + px(18.) > current + viewport_height {
        cursor_y + px(18.) - viewport_height
    } else {
        current
    };
    scroll
        .max(px(0.))
        .min((content_height - viewport_height).max(px(0.)))
}

fn visual_position_for_index(line: &WrappedLine, index: usize) -> Option<Point<Pixels>> {
    let position = line.position_for_index(index, px(18.))?;
    // GPUI assigns a wrap boundary to the prior row. A caret at the boundary
    // belongs with the first glyph of the following row instead.
    if let Some((next, _)) = line
        .text
        .grapheme_indices(true)
        .find(|(next, _)| *next > index)
    {
        if let Some(next_position) = line.position_for_index(next, px(18.)) {
            return Some(prefer_next_visual_row(position, next_position));
        }
    }
    Some(position)
}

actions!(
    settings_search_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        ShowCharacterPalette,
        Paste,
        Cut,
        Copy,
        Newline,
        Up,
        Down,
    ]
);

pub(super) struct SettingsSearchInput {
    focus_handle: FocusHandle,
    pub(super) content: SharedString,
    placeholder: SharedString,
    multiline: bool,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_wrapped: Vec<WrappedLine>,
    scroll_y: Pixels,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
}

impl SettingsSearchInput {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        Self::with_placeholder(cx, "Search settings")
    }

    pub(super) fn with_placeholder(
        cx: &mut Context<Self>,
        placeholder: impl Into<SharedString>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: "".into(),
            placeholder: placeholder.into(),
            multiline: false,
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_wrapped: Vec::new(),
            scroll_y: px(0.),
            last_bounds: None,
            is_selecting: false,
        }
    }

    pub(super) fn multiline(cx: &mut Context<Self>, placeholder: impl Into<SharedString>) -> Self {
        let mut input = Self::with_placeholder(cx, placeholder);
        input.multiline = true;
        input
    }

    fn newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        }
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(-1., cx);
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.move_vertical(1., cx);
    }

    fn move_vertical(&mut self, direction: f32, cx: &mut Context<Self>) {
        if !self.multiline {
            return;
        }
        let (Some(bounds), Some(cursor)) = (
            self.last_bounds,
            self.wrapped_position(self.cursor_offset()),
        ) else {
            return;
        };
        let target = point(
            bounds.left() + cursor.x,
            bounds.top() + cursor.y - self.scroll_y + px(18.) * direction,
        );
        self.move_to(self.index_for_mouse_position(target), cx);
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx)
        }
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.is_selecting = true;

        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        }
    }

    fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            if self.multiline {
                self.replace_text_in_range(None, &text.replace("\r\n", "\n"), window, cx);
            } else {
                self.replace_text_in_range(None, &text.replace(['\r', '\n'], " "), window, cx);
            }
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }

        let Some(bounds) = self.last_bounds.as_ref() else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        if self.multiline {
            let mut top = bounds.top();
            let mut start = 0;
            for line in &self.last_wrapped {
                let height = line.size(px(18.)).height;
                if position.y + self.scroll_y < top + height {
                    return start
                        + line
                            .closest_index_for_position(
                                point(position.x - bounds.left(), position.y + self.scroll_y - top),
                                px(18.),
                            )
                            .unwrap_or_else(|index| index);
                }
                start = next_hard_line_start(&self.content, start, line.len());
                top += height;
            }
            self.content.len()
        } else {
            self.last_layout
                .as_ref()
                .map(|line| line.closest_index_for_x(position.x - bounds.left()))
                .unwrap_or(0)
        }
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    pub(super) fn clear(&mut self, cx: &mut Context<Self>) {
        self.content = "".into();
        self.selected_range = 0..0;
        self.selection_reversed = false;
        self.marked_range = None;
        self.last_layout = None;
        self.last_wrapped.clear();
        self.scroll_y = px(0.);
        self.last_bounds = None;
        self.is_selecting = false;
        cx.notify();
    }
}

impl EntityInputHandler for SettingsSearchInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.marked_range.take();
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|selected| composition_selection(range.start, new_text, selected.clone()))
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());

        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if self.multiline {
            let range = self.range_from_utf16(&range_utf16);
            let position = self.wrapped_position(range.start)?;
            return Some(Bounds::new(
                point(
                    bounds.left() + position.x,
                    bounds.top() + position.y - self.scroll_y,
                ),
                size(px(2.), px(18.)),
            ));
        }
        let last_layout = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() + last_layout.x_for_index(range.start),
                bounds.top(),
            ),
            point(
                bounds.left() + last_layout.x_for_index(range.end),
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        if self.multiline {
            return Some(self.offset_to_utf16(self.index_for_mouse_position(point)));
        }
        let line_point = self.last_bounds?.localize(&point)?;
        let last_layout = self.last_layout.as_ref()?;

        assert_eq!(last_layout.text, self.content);
        let utf8_index = last_layout.index_for_x(point.x - line_point.x)?;
        Some(self.offset_to_utf16(utf8_index))
    }
}

impl SettingsSearchInput {
    fn wrapped_position(&self, offset: usize) -> Option<Point<Pixels>> {
        let mut start = 0;
        let mut top = px(0.);
        for line in &self.last_wrapped {
            let end = start + line.len();
            if offset <= end {
                let local = visual_position_for_index(line, offset - start)?;
                return Some(point(local.x, top + local.y));
            }
            top += line.size(px(18.)).height;
            start = next_hard_line_start(&self.content, start, line.len());
        }
        None
    }
}

struct SearchTextElement {
    input: Entity<SettingsSearchInput>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    wrapped: Vec<WrappedLine>,
    scroll_y: Pixels,
    cursor: Option<PaintQuad>,
    selection: Vec<PaintQuad>,
}

impl IntoElement for SearchTextElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for SearchTextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = if self.input.read(cx).multiline {
            relative(1.).into()
        } else {
            window.line_height().into()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();

        let (display_text, text_color) = if content.is_empty() {
            (input.placeholder.clone(), style.color.opacity(0.55))
        } else {
            (content, style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        if input.multiline {
            let wrapped = window
                .text_system()
                .shape_text(
                    display_text,
                    font_size,
                    &runs,
                    Some(bounds.size.width),
                    None,
                )
                .unwrap_or_default()
                .into_iter()
                .collect::<Vec<_>>();
            let mut start = 0;
            let mut top = px(0.);
            let mut cursor_position = None;
            for line in &wrapped {
                let end = start + line.len();
                if cursor >= start && cursor <= end {
                    cursor_position = visual_position_for_index(line, cursor - start)
                        .map(|position| point(position.x, top + position.y));
                    break;
                }
                start = next_hard_line_start(&input.content, start, line.len());
                top += line.size(px(18.)).height;
            }
            let content_height = wrapped
                .iter()
                .fold(px(0.), |height, line| height + line.size(px(18.)).height);
            let scroll_y = cursor_follow_scroll(
                input.scroll_y,
                cursor_position.map_or(px(0.), |position| position.y),
                bounds.size.height,
                content_height,
            );
            let cursor_quad = cursor_position.map(|position| {
                fill(
                    Bounds::new(
                        point(
                            bounds.left() + position.x,
                            bounds.top() + position.y - scroll_y,
                        ),
                        size(px(2.), px(18.)),
                    ),
                    style.color,
                )
            });
            let mut selection = Vec::new();
            if !selected_range.is_empty() {
                let position_for = |offset: usize| {
                    let mut start = 0;
                    let mut top = px(0.);
                    for line in &wrapped {
                        let end = start + line.len();
                        if offset <= end {
                            return visual_position_for_index(line, offset - start)
                                .map(|position| point(position.x, top + position.y));
                        }
                        start = next_hard_line_start(&input.content, start, line.len());
                        top += line.size(px(18.)).height;
                    }
                    None
                };
                for (index, grapheme) in input.content.grapheme_indices(true) {
                    if index < selected_range.start || index >= selected_range.end {
                        continue;
                    }
                    let (Some(from), Some(to)) =
                        (position_for(index), position_for(index + grapheme.len()))
                    else {
                        continue;
                    };
                    if from.y == to.y && to.x > from.x {
                        selection.push(fill(
                            Bounds::new(
                                point(bounds.left() + from.x, bounds.top() + from.y - scroll_y),
                                size(to.x - from.x, px(18.)),
                            ),
                            rgba(0x829e8266),
                        ));
                    }
                }
            }
            return PrepaintState {
                line: None,
                wrapped,
                scroll_y,
                cursor: cursor_quad,
                selection,
            };
        }
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);

        let cursor_pos = line.x_for_index(cursor);
        let (selection, cursor) = if selected_range.is_empty() {
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + cursor_pos, bounds.top()),
                        size(px(2.), bounds.bottom() - bounds.top()),
                    ),
                    style.color,
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + line.x_for_index(selected_range.start),
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + line.x_for_index(selected_range.end),
                            bounds.bottom(),
                        ),
                    ),
                    rgba(0x829e8266),
                )),
                None,
            )
        };
        PrepaintState {
            line: Some(line),
            wrapped: Vec::new(),
            scroll_y: px(0.),
            cursor,
            selection: selection.into_iter().collect(),
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for selection in prepaint.selection.drain(..) {
                window.paint_quad(selection)
            }
            if prepaint.wrapped.is_empty() {
                let line = prepaint.line.take().unwrap();
                line.paint(bounds.origin, window.line_height(), window, cx)
                    .unwrap();
                self.input.update(cx, |input, _cx| {
                    input.last_layout = Some(line);
                    input.last_bounds = Some(bounds);
                });
            } else {
                let mut top = bounds.top() - prepaint.scroll_y;
                for line in &prepaint.wrapped {
                    line.paint(
                        point(bounds.left(), top),
                        px(18.),
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    )
                    .unwrap();
                    top += line.size(px(18.)).height;
                }
                self.input.update(cx, |input, _cx| {
                    input.last_layout = None;
                    input.last_wrapped = std::mem::take(&mut prepaint.wrapped);
                    input.last_bounds = Some(bounds);
                    input.scroll_y = prepaint.scroll_y;
                });
            }

            if focus_handle.is_focused(window) {
                if let Some(cursor) = prepaint.cursor.take() {
                    window.paint_quad(cursor);
                }
            }
        });
    }
}

impl Render for SettingsSearchInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .key_context("SettingsSearchInput")
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::show_character_palette))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::newline))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .h_full()
            .w_full()
            .when(!self.multiline, |this| this.items_center())
            .line_height(px(18.))
            .text_size(px(12.))
            .child(
                div()
                    .w_full()
                    .child(SearchTextElement { input: cx.entity() }),
            )
    }
}

impl Focusable for SettingsSearchInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{cursor_follow_scroll, next_hard_line_start, prefer_next_visual_row};
    use gpui::{point, px};

    #[test]
    fn exact_wrap_boundary_prefers_following_row() {
        assert_eq!(
            prefer_next_visual_row(point(px(97.), px(0.)), point(px(12.), px(18.))),
            point(px(0.), px(18.))
        );
        assert_eq!(
            prefer_next_visual_row(point(px(24.), px(18.)), point(px(38.), px(18.))),
            point(px(24.), px(18.))
        );
    }

    #[test]
    fn cursor_follow_scroll_keeps_caret_in_two_line_viewport() {
        assert_eq!(
            cursor_follow_scroll(px(0.), px(36.), px(36.), px(90.)),
            px(18.)
        );
        assert_eq!(
            cursor_follow_scroll(px(36.), px(0.), px(36.), px(90.)),
            px(0.)
        );
        assert_eq!(
            cursor_follow_scroll(px(36.), px(18.), px(36.), px(90.)),
            px(18.)
        );
        assert_eq!(
            cursor_follow_scroll(px(0.), px(0.), px(36.), px(18.)),
            px(0.)
        );
    }

    #[test]
    fn line_offsets_advance_only_for_explicit_newlines() {
        let soft_wrapped = "alpha beta";
        assert_eq!(
            next_hard_line_start(soft_wrapped, 0, soft_wrapped.len()),
            10
        );

        let hard_wrapped = "alpha\nbeta\n";
        let second = next_hard_line_start(hard_wrapped, 0, 5);
        assert_eq!(second, 6);
        let trailing_empty = next_hard_line_start(hard_wrapped, second, 4);
        assert_eq!(trailing_empty, 11);
        assert_eq!(next_hard_line_start(hard_wrapped, trailing_empty, 0), 11);
    }
}
