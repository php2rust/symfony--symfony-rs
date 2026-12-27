//! `Symfony\Component\Tui\Widget\InputWidget`: a single-line text input
//! with horizontal scrolling, readline-style editing and bracketed paste.
//!
//! Upstream: symfony/tui Widget/InputWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent, the focus manager and the application, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::util::{Line, string_utils};
use super::{
    AbstractWidget, BracketedPasteTrait, FocusableInterface, FocusableTrait, InputCallback,
    KeybindingLabels, KeybindingsTrait, Lines, Widget,
};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::event::{CancelEvent, ChangeEvent, SubmitEvent};
use crate::input::{Bindings, Keybindings, key};
use crate::php::grapheme_str_split;
use crate::render::RenderContext;
use crate::style::CursorShape;

/// An edit of the line, and whether it changed anything.
type LineEdit = fn(&mut Line) -> bool;

/// `InputWidget`.
pub struct InputWidget {
    base: AbstractWidget,
    paste: BracketedPasteTrait,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    line: RefCell<Line>,
    prompt: RefCell<Vec<u8>>,
    submitted: Cell<bool>,
}

/// The visible width of bytes, as an int.
fn width(bytes: &[u8]) -> i64 {
    i64::try_from(AnsiUtils::visible_width(bytes)).unwrap_or(i64::MAX)
}

impl InputWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\InputWidget";

    /// `new InputWidget()`.
    #[must_use]
    pub fn new() -> Rc<Self> {
        Self::with_keybindings(None)
    }

    /// `new InputWidget($keybindings)`.
    #[must_use]
    pub fn with_keybindings(keybindings: Option<Rc<Keybindings>>) -> Rc<Self> {
        let widget = Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            paste: BracketedPasteTrait::default(),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            line: RefCell::new(Line::new(Vec::new(), 0)),
            prompt: RefCell::new(b"> ".to_vec()),
            submitted: Cell::new(false),
        };
        if keybindings.is_some() {
            widget
                .keybindings
                .set_keybindings(&widget.base, keybindings);
        }

        AbstractWidget::share(widget)
    }

    /// `onSubmit()`.
    pub fn on_submit(&self, callback: impl Fn(&mut SubmitEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `onCancel()`.
    pub fn on_cancel(&self, callback: impl Fn(&mut CancelEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `onChange()`.
    pub fn on_change(&self, callback: impl Fn(&mut ChangeEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `getValue()`.
    #[must_use]
    pub fn get_value(&self) -> Vec<u8> {
        self.line.borrow().get_text().to_vec()
    }

    /// `wasSubmitted()`.
    #[must_use]
    pub fn was_submitted(&self) -> bool {
        self.submitted.get()
    }

    /// `setPrompt()`.
    pub fn set_prompt(&self, prompt: impl Into<Vec<u8>>) -> &Self {
        let prompt = prompt.into();
        if *self.prompt.borrow() != prompt {
            self.prompt.replace(prompt);
            self.base.invalidate();
        }
        self
    }

    /// `setValue()`: the value without line breaks and control bytes, the
    /// cursor at its end.
    pub fn set_value(&self, value: impl AsRef<[u8]>) -> &Self {
        let value = string_utils::strip_control_bytes(&remove_line_breaks(
            &string_utils::sanitize_utf8(value.as_ref()),
        ));

        // When setting a new value, move cursor to the end of the string
        let new_cursor = value.len();
        let changed = {
            let line = self.line.borrow();
            line.get_text() != value.as_slice() || line.get_cursor() != new_cursor
        };
        if changed {
            let mut line = self.line.borrow_mut();
            line.set_text(value);
            line.set_cursor(i64::try_from(new_cursor).unwrap_or(i64::MAX));
            drop(line);
            self.base.invalidate();
        }
        self
    }

    /// `setFocused()`: also requests a render.
    pub fn set_focused(&self, focused: bool) -> &Self {
        if self.focusable.is_focused() != focused {
            self.focusable.set_focused(&self.base, focused);
            if let Some(context) = self.base.get_context() {
                context.request_render(false);
            }
        }
        self
    }

    /// `isFocused()`.
    #[must_use]
    pub fn is_focused(&self) -> bool {
        self.focusable.is_focused()
    }

    /// `getKeybindings()`: the defaults, the TUI's, then the widget's own.
    #[must_use]
    pub fn get_keybindings(&self) -> Keybindings {
        self.keybindings
            .get_keybindings(&self.base, Self::get_default_keybindings())
    }

    /// `setKeybindings()`.
    pub fn set_keybindings(&self, keybindings: Option<Rc<Keybindings>>) -> &Self {
        self.keybindings.set_keybindings(&self.base, keybindings);
        self
    }

    /// `getKeybindingLabels()`.
    #[must_use]
    pub fn get_keybinding_labels(&self) -> KeybindingLabels {
        self.keybindings.get_keybinding_labels().unwrap_or_default()
    }

    /// `setKeybindingLabels()`.
    pub fn set_keybinding_labels(&self, labels: Option<KeybindingLabels>) -> &Self {
        self.keybindings.set_keybinding_labels(&self.base, labels);
        self
    }

    /// `onInput()`: a callback that sees the input first, and consumes it
    /// by returning true.
    pub fn on_input(&self, callback: Option<InputCallback>) -> &Self {
        self.keybindings.on_input(callback);
        self
    }

    /// `handleInput()`.
    pub fn handle_input(&self, data: &[u8]) {
        if self.keybindings.input_handled(data) {
            return;
        }

        let (before_value, before_cursor) = {
            let line = self.line.borrow();
            (line.get_text().to_vec(), line.get_cursor())
        };

        self.route_input(data.to_vec());

        let line = self.line.borrow();
        let moved_only =
            line.get_text() == before_value.as_slice() && line.get_cursor() != before_cursor;
        drop(line);
        if moved_only {
            self.base.invalidate();
        }
    }

    /// The body of `handleInput()`'s `try`.
    fn route_input(&self, mut data: Vec<u8>) {
        // Handle bracketed paste mode
        if let Some(pasted_text) = self.paste.process_bracketed_paste(&mut data) {
            self.handle_paste(&pasted_text);
        }

        // Nothing left to route once the paste bytes are peeled off; an
        // empty chunk is not a keystroke and not text to insert.
        if data.is_empty() {
            return;
        }

        let kb = self.get_keybindings();

        // Cancel
        if kb.matches(&data, "select_cancel") {
            self.submitted.set(false);
            if let Some(this) = self.base.this() {
                self.base.dispatch(&mut CancelEvent::new(this));
            }
            return;
        }

        // Submit
        if kb.matches(&data, "submit") || data == b"\n" {
            self.submitted.set(true);
            if let Some(this) = self.base.this() {
                let value = self.get_value();
                self.base.dispatch(&mut SubmitEvent::new(this, value));
            }
            return;
        }

        // Deletion (line-level, then word-level, then char-level)
        let deletions: [(&str, LineEdit); 5] = [
            ("delete_to_line_start", |line| {
                !line.delete_to_start().is_empty()
            }),
            ("delete_to_line_end", |line| {
                !line.delete_to_end().is_empty()
            }),
            ("delete_word_backward", |line| {
                !line.delete_word_backward().is_empty()
            }),
            ("delete_char_backward", Line::delete_char_backward),
            ("delete_char_forward", Line::delete_char_forward),
        ];
        for (action, delete) in deletions {
            if kb.matches(&data, action) {
                let deleted = delete(&mut self.line.borrow_mut());
                if deleted {
                    self.notify_change();
                }
                return;
            }
        }

        // Cursor movement
        let movements: [(&str, LineEdit); 6] = [
            ("cursor_left", Line::move_cursor_left),
            ("cursor_right", Line::move_cursor_right),
            ("cursor_line_start", Line::move_cursor_to_start),
            ("cursor_line_end", Line::move_cursor_to_end),
            ("cursor_word_left", Line::move_word_backward),
            ("cursor_word_right", Line::move_word_forward),
        ];
        for (action, movement) in movements {
            if kb.matches(&data, action) {
                movement(&mut self.line.borrow_mut());
                return;
            }
        }

        // Regular character input
        let data = kb
            .get_parser()
            .decode_printable(&data)
            .map_or(data, String::into_bytes);
        if !string_utils::has_control_chars(&data) {
            let data = string_utils::sanitize_utf8(&data);
            if data.is_empty() {
                return;
            }
            self.line.borrow_mut().insert(&data);
            self.notify_change();
        }
    }

    /// `getDefaultKeybindings()`.
    #[must_use]
    pub fn get_default_keybindings() -> Bindings {
        let bindings: [(&str, &[&str]); 13] = [
            ("cursor_left", &[key::LEFT, "ctrl+b"]),
            ("cursor_right", &[key::RIGHT, "ctrl+f"]),
            ("cursor_word_left", &["alt+left", "ctrl+left", "alt+b"]),
            ("cursor_word_right", &["alt+right", "ctrl+right", "alt+f"]),
            ("cursor_line_start", &[key::HOME, "ctrl+a"]),
            ("cursor_line_end", &[key::END, "ctrl+e"]),
            ("delete_char_backward", &[key::BACKSPACE, "shift+backspace"]),
            (
                "delete_char_forward",
                &[key::DELETE, "ctrl+d", "shift+delete"],
            ),
            ("delete_word_backward", &["ctrl+w", "alt+backspace"]),
            ("delete_to_line_start", &["ctrl+u"]),
            ("delete_to_line_end", &["ctrl+k"]),
            ("submit", &[key::ENTER]),
            ("select_cancel", &[key::ESCAPE, "ctrl+c"]),
        ];

        bindings
            .into_iter()
            .map(|(action, keys)| {
                (
                    action.to_owned(),
                    keys.iter().map(|&key| key.to_owned()).collect(),
                )
            })
            .collect()
    }

    fn handle_paste(&self, text: &[u8]) {
        // Pasted bytes are untrusted: a paste can carry escape sequences that
        // would be replayed verbatim to the terminal on the next render.
        let clean_text = string_utils::decode_ctrl_letter_keys(&string_utils::sanitize_utf8(text));
        // Clean pasted text - remove newlines
        let clean_text = string_utils::strip_control_bytes(&remove_line_breaks(&clean_text));
        if clean_text.is_empty() {
            return;
        }

        self.line.borrow_mut().insert(&clean_text);
        self.notify_change();
    }

    fn notify_change(&self) {
        self.base.invalidate();
        if let Some(this) = self.base.this() {
            let value = self.get_value();
            self.base.dispatch(&mut ChangeEvent::new(this, value));
        }
    }
}

impl Widget for InputWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        let columns = context.get_columns();
        let prompt = self.prompt.borrow().clone();
        let available_columns = columns - width(&prompt);

        if available_columns <= 0 {
            return Ok(vec![AnsiUtils::truncate_to_width(
                &prompt, columns, b"", true,
            )]);
        }

        let line = self.line.borrow();
        let value = line.get_text().to_vec();
        let cursor = line.get_cursor();
        drop(line);

        // Split into graphemes for width-aware scrolling
        let graphemes = grapheme_str_split(&value);

        // Find cursor grapheme index from byte offset
        let mut cursor_grapheme_index = graphemes.len();
        let mut byte_pos = 0;
        for (i, g) in graphemes.iter().enumerate() {
            if cursor < byte_pos + g.len() {
                cursor_grapheme_index = i;
                break;
            }
            byte_pos += g.len();
        }

        let total_width = width(&value);
        let (visible_graphemes, cursor_visible_index) = if total_width < available_columns {
            (graphemes.clone(), cursor_grapheme_index)
        } else {
            // Horizontal scrolling in grapheme/display-width space
            let at_end = cursor_grapheme_index == graphemes.len();
            let scroll_columns = if at_end {
                available_columns - 1
            } else {
                available_columns
            };
            let half_columns = scroll_columns.div_euclid(2);

            // Measure display width of graphemes before cursor
            let width_before_cursor = width(&graphemes[..cursor_grapheme_index].concat());

            if width_before_cursor < half_columns {
                // Cursor near start, take graphemes from the beginning that fit
                (
                    take_graphemes_by_width(&graphemes, 0, scroll_columns),
                    cursor_grapheme_index,
                )
            } else if width_before_cursor > total_width - half_columns {
                // Cursor near end, take graphemes from the end that fit
                let visible = take_graphemes_from_end_by_width(&graphemes, scroll_columns);
                let start_index = graphemes.len() - visible.len();
                (visible, cursor_grapheme_index - start_index)
            } else {
                // Cursor in middle, center around cursor
                let (visible, start_index) = take_graphemes_centered_by_width(
                    &graphemes,
                    cursor_grapheme_index,
                    scroll_columns,
                );
                (visible, cursor_grapheme_index - start_index)
            }
        };

        // Build before/at/after cursor from visible graphemes
        let before_cursor =
            visible_graphemes[..cursor_visible_index.min(visible_graphemes.len())].concat();
        let at_cursor: &[u8] = visible_graphemes
            .get(cursor_visible_index)
            .copied()
            .unwrap_or(b" ");
        let after_cursor = visible_graphemes
            .get(cursor_visible_index + 1..)
            .map_or_default(<[&[u8]]>::concat);

        let this: &dyn Widget = self;
        let cursor_style = this.resolve_element("cursor");
        let marker = if self.focusable.is_focused() {
            AnsiUtils::cursor_marker(
                cursor_style
                    .get_cursor_shape()
                    .unwrap_or(CursorShape::Block),
            )
        } else {
            Vec::new()
        };
        let text_with_cursor =
            [before_cursor.as_slice(), &marker, at_cursor, &after_cursor].concat();

        // Pad to width
        let visual_length = width(&text_with_cursor);
        let padding =
            vec![b' '; usize::try_from((available_columns - visual_length).max(0)).unwrap_or(0)];
        let line = [prompt.as_slice(), &text_with_cursor, &padding].concat();

        Ok(vec![line])
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }
}

impl FocusableInterface for InputWidget {
    fn is_focused(&self) -> bool {
        Self::is_focused(self)
    }

    fn set_focused(&self, focused: bool) {
        Self::set_focused(self, focused);
    }

    fn on_input(&self, callback: Option<InputCallback>) {
        Self::on_input(self, callback);
    }

    fn handle_input(&self, data: &[u8]) {
        Self::handle_input(self, data);
    }

    fn get_keybindings(&self) -> Keybindings {
        Self::get_keybindings(self)
    }

    fn set_keybindings(&self, keybindings: Option<Rc<Keybindings>>) {
        Self::set_keybindings(self, keybindings);
    }

    fn get_keybinding_labels(&self) -> KeybindingLabels {
        Self::get_keybinding_labels(self)
    }

    fn set_keybinding_labels(&self, labels: Option<KeybindingLabels>) {
        Self::set_keybinding_labels(self, labels);
    }
}

/// `str_replace(["\r\n", "\r", "\n"], '', $text)`.
fn remove_line_breaks(text: &[u8]) -> Vec<u8> {
    text.iter()
        .copied()
        .filter(|&b| b != b'\r' && b != b'\n')
        .collect()
}

fn take_graphemes_by_width<'a>(
    graphemes: &[&'a [u8]],
    start_index: usize,
    max_width: i64,
) -> Vec<&'a [u8]> {
    let mut result = Vec::new();
    let mut total = 0;
    for &grapheme in graphemes.iter().skip(start_index) {
        let gw = width(grapheme);
        if total + gw > max_width {
            break;
        }
        result.push(grapheme);
        total += gw;
    }
    result
}

fn take_graphemes_from_end_by_width<'a>(graphemes: &[&'a [u8]], max_width: i64) -> Vec<&'a [u8]> {
    let mut result = Vec::new();
    let mut total = 0;
    for &grapheme in graphemes.iter().rev() {
        let gw = width(grapheme);
        if total + gw > max_width {
            break;
        }
        result.insert(0, grapheme);
        total += gw;
    }
    result
}

fn take_graphemes_centered_by_width<'a>(
    graphemes: &[&'a [u8]],
    center_index: usize,
    max_width: i64,
) -> (Vec<&'a [u8]>, usize) {
    let half_width = max_width.div_euclid(2);

    // Expand left from center until we reach halfWidth
    let mut start_index = center_index;
    let mut left_width = 0;
    while start_index > 0 {
        let gw = width(graphemes[start_index - 1]);
        if left_width + gw > half_width {
            break;
        }
        start_index -= 1;
        left_width += gw;
    }

    // Take graphemes from startIndex that fit within maxWidth
    (
        take_graphemes_by_width(graphemes, start_index, max_width),
        start_index,
    )
}
