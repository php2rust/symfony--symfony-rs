//! `Symfony\Component\Tui\Widget\EditorWidget`: a multi-line text editor
//! with word wrapping, scrolling, undo and redo, a kill ring, character
//! jumps and bracketed paste.
//!
//! Upstream: symfony/tui Widget/EditorWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent, the focus manager and the application, and a kill ring by documents, as PHP objects"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::editor::editor_document::{EditorDocument, PasteMarker};
use super::editor::editor_renderer::EditorRenderer;
use super::editor::editor_viewport::EditorViewport;
use super::util::{KillRing, string_utils};
use super::{
    AbstractWidget, BracketedPasteTrait, FocusableInterface, FocusableTrait, InputCallback,
    KeybindingLabels, KeybindingsTrait, Lines, VerticallyExpandableInterface, Widget,
};
use crate::Result;
use crate::event::{CancelEvent, ChangeEvent, SubmitEvent};
use crate::input::{Bindings, Keybindings, key};
use crate::render::RenderContext;
use crate::style::CursorShape;

/// A document method that edits the text, and whether it changed it.
type Edit = fn(&mut EditorDocument) -> bool;

/// `EditorWidget`.
pub struct EditorWidget {
    base: AbstractWidget,
    paste: BracketedPasteTrait,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    document: RefCell<EditorDocument>,
    viewport: RefCell<EditorViewport>,
    editor_renderer: EditorRenderer,
    min_visible_lines: Cell<i64>,
    max_visible_lines: Cell<Option<i64>>,
    vertically_expanded: Cell<bool>,
    last_columns: Cell<i64>,
    submitted: Cell<bool>,
}

impl EditorWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\EditorWidget";

    /// `new EditorWidget()`.
    #[must_use]
    pub fn new() -> Rc<Self> {
        Self::with(None, None)
    }

    /// `new EditorWidget($keybindings, $killRing)`.
    #[must_use]
    pub fn with(
        keybindings: Option<Rc<Keybindings>>,
        kill_ring: Option<Rc<RefCell<KillRing>>>,
    ) -> Rc<Self> {
        let widget = Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            paste: BracketedPasteTrait::default(),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            document: RefCell::new(EditorDocument::new(kill_ring)),
            viewport: RefCell::new(EditorViewport::new()),
            editor_renderer: EditorRenderer::new(),
            min_visible_lines: Cell::new(0),
            max_visible_lines: Cell::new(None),
            vertically_expanded: Cell::new(false),
            last_columns: Cell::new(i64::MAX),
            submitted: Cell::new(false),
        };
        if keybindings.is_some() {
            widget
                .keybindings
                .set_keybindings(&widget.base, keybindings);
        }

        AbstractWidget::share(widget)
    }

    /// `getText()`.
    #[must_use]
    pub fn get_text(&self) -> Vec<u8> {
        self.document.borrow().get_text()
    }

    /// `wasSubmitted()`.
    #[must_use]
    pub fn was_submitted(&self) -> bool {
        self.submitted.get()
    }

    /// `getPasteMarkers()`.
    #[must_use]
    pub fn get_paste_markers(&self) -> Vec<PasteMarker> {
        self.document.borrow().get_paste_markers().to_vec()
    }

    /// `setText()`.
    pub fn set_text(&self, text: impl AsRef<[u8]>) -> &Self {
        let changed = self.document.borrow_mut().set_text(text.as_ref());
        if changed {
            self.viewport.borrow_mut().reset();
            self.base.invalidate();
        }
        self
    }

    /// `setMinVisibleLines()`.
    pub fn set_min_visible_lines(&self, min_visible_lines: i64) -> &Self {
        let min_visible_lines = min_visible_lines.max(0);
        if self.min_visible_lines.get() != min_visible_lines {
            self.min_visible_lines.set(min_visible_lines);
            self.base.invalidate();
        }
        self
    }

    /// `setMaxVisibleLines()`.
    pub fn set_max_visible_lines(&self, max_visible_lines: Option<i64>) -> &Self {
        let max_visible_lines = max_visible_lines.map(|max| max.max(1));
        if self.max_visible_lines.get() != max_visible_lines {
            self.max_visible_lines.set(max_visible_lines);
            self.base.invalidate();
        }
        self
    }

    /// `expandVertically()`.
    pub fn expand_vertically(&self, expand: bool) -> &Self {
        if self.vertically_expanded.get() != expand {
            self.vertically_expanded.set(expand);
            self.base.invalidate();
        }
        self
    }

    /// `isVerticallyExpanded()`.
    #[must_use]
    pub fn is_vertically_expanded(&self) -> bool {
        self.vertically_expanded.get()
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

    /// `onInput()`.
    pub fn on_input(&self, callback: Option<InputCallback>) -> &Self {
        self.keybindings.on_input(callback);
        self
    }

    /// The document. Rust only: upstream's tests read the private
    /// `$document` by reflection.
    #[must_use]
    pub const fn document(&self) -> &RefCell<EditorDocument> {
        &self.document
    }

    /// `handleInput()`.
    #[expect(
        clippy::too_many_lines,
        reason = "upstream routes every key in this one method; the order of the checks matters"
    )]
    pub fn handle_input(&self, data: &[u8]) {
        if self.keybindings.input_handled(data) {
            return;
        }

        let mut data = data.to_vec();

        // Handle bracketed paste
        if let Some(pasted_text) = self.paste.process_bracketed_paste(&mut data) {
            self.document.borrow_mut().handle_paste(&pasted_text);
            self.notify_change();
        }

        // Nothing left to route once the paste bytes are peeled off, and the
        // handling below reads $data[0].
        if data.is_empty() {
            return;
        }

        let kb = self.get_keybindings();

        // Handle character jump mode (awaiting next character to jump to)
        let jump_mode = self.document.borrow().get_jump_mode().map(str::to_owned);
        if let Some(direction) = jump_mode {
            if kb.matches(&data, "jump_forward") || kb.matches(&data, "jump_backward") {
                self.document.borrow_mut().set_jump_mode(None);
                return;
            }

            let char = kb
                .get_parser()
                .decode_printable(&data)
                .map_or_else(|| data.clone(), String::into_bytes);
            if char.first().is_some_and(|&b| b >= 32) && !char.starts_with(b"\x1b") {
                let jumped = {
                    let mut document = self.document.borrow_mut();
                    document.set_jump_mode(None);
                    document.jump_to_char(&char, &direction)
                };
                if jumped {
                    self.base.invalidate();
                }
                return;
            }

            // Control character - cancel and fall through to normal handling
            self.document.borrow_mut().set_jump_mode(None);
        }

        // Copy (leave to parent)
        if kb.matches(&data, "copy") {
            return;
        }

        // Undo/Redo, then the kill ring
        let history: [(&str, Edit); 4] = [
            ("undo", EditorDocument::undo),
            ("redo", EditorDocument::redo),
            ("yank", EditorDocument::yank),
            ("yank_pop", EditorDocument::yank_pop),
        ];
        for (action, edit) in history {
            if kb.matches(&data, action) {
                self.edit(edit);
                return;
            }
        }

        // New line (check before submit to allow Shift+Enter)
        if kb.matches(&data, "new_line") {
            self.document.borrow_mut().insert_new_line();
            self.notify_change();
            return;
        }

        // Submit
        if kb.matches(&data, "submit") {
            self.submitted.set(true);
            if let Some(this) = self.base.this() {
                let text = self.get_text();
                self.base.dispatch(&mut SubmitEvent::new(this, text));
            }
            return;
        }

        // Navigation
        let columns = self.last_columns.get();
        if kb.matches(&data, "cursor_up") {
            {
                let mut document = self.document.borrow_mut();
                if !document.move_cursor_up(columns) {
                    document.move_to_line_start();
                }
            }
            self.base.invalidate();
            return;
        }

        if kb.matches(&data, "cursor_down") {
            {
                let mut document = self.document.borrow_mut();
                if !document.move_cursor_down(columns) {
                    document.move_to_line_end();
                }
            }
            self.base.invalidate();
            return;
        }

        let movements: [(&str, Edit); 6] = [
            ("cursor_left", EditorDocument::move_cursor_left),
            ("cursor_right", EditorDocument::move_cursor_right),
            ("cursor_line_start", EditorDocument::move_to_line_start),
            ("cursor_line_end", EditorDocument::move_to_line_end),
            ("cursor_word_left", EditorDocument::move_word_backwards),
            ("cursor_word_right", EditorDocument::move_word_forwards),
        ];
        for (action, movement) in movements {
            if kb.matches(&data, action) {
                self.move_cursor(movement);
                return;
            }
        }

        // Page scroll
        if kb.matches(&data, "page_up") {
            let rows = -self.get_page_size();
            if self
                .document
                .borrow_mut()
                .move_cursor_by_rows(rows, columns)
            {
                self.base.invalidate();
            }
            return;
        }

        if kb.matches(&data, "page_down") {
            let rows = self.get_page_size();
            if self
                .document
                .borrow_mut()
                .move_cursor_by_rows(rows, columns)
            {
                self.base.invalidate();
            }
            return;
        }

        // Character jump mode triggers
        if kb.matches(&data, "jump_forward") {
            self.document.borrow_mut().set_jump_mode(Some("forward"));
            return;
        }

        if kb.matches(&data, "jump_backward") {
            self.document.borrow_mut().set_jump_mode(Some("backward"));
            return;
        }

        // Deletion (line-level, then word-level, then char-level)
        let deletions: [(&str, Edit); 7] = [
            ("delete_line", EditorDocument::delete_line),
            ("delete_to_line_end", EditorDocument::delete_to_line_end),
            ("delete_to_line_start", EditorDocument::delete_to_line_start),
            ("delete_word_backward", EditorDocument::delete_word_backward),
            ("delete_word_forward", EditorDocument::delete_word_forward),
            ("delete_char_backward", EditorDocument::delete_char_backward),
            ("delete_char_forward", EditorDocument::delete_char_forward),
        ];
        for (action, delete) in deletions {
            if kb.matches(&data, action) {
                self.edit(delete);
                return;
            }
        }

        // Cancel
        if kb.matches(&data, "select_cancel") {
            self.submitted.set(false);
            if let Some(this) = self.base.this() {
                self.base.dispatch(&mut CancelEvent::new(this));
            }
            return;
        }

        // Shift+Space - insert regular space
        if self.get_keybindings().matches(&data, "insert_space") {
            self.document.borrow_mut().insert_text(b" ");
            self.notify_change();
            return;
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
            self.document.borrow_mut().insert_text(&data);
            self.notify_change();
        }
    }

    /// `getDefaultKeybindings()`.
    #[must_use]
    pub fn get_default_keybindings() -> Bindings {
        let bindings: [(&str, &[&str]); 28] = [
            // Cursor movement
            ("cursor_up", &[key::UP]),
            ("cursor_down", &[key::DOWN]),
            ("cursor_left", &[key::LEFT, "ctrl+b"]),
            ("cursor_right", &[key::RIGHT, "ctrl+f"]),
            ("cursor_word_left", &["alt+left", "ctrl+left", "alt+b"]),
            ("cursor_word_right", &["alt+right", "ctrl+right", "alt+f"]),
            ("cursor_line_start", &[key::HOME, "ctrl+a"]),
            ("cursor_line_end", &[key::END, "ctrl+e"]),
            ("jump_forward", &["ctrl+]"]),
            ("jump_backward", &["ctrl+alt+]"]),
            ("page_up", &[key::PAGE_UP]),
            ("page_down", &[key::PAGE_DOWN]),
            // Deletion
            ("delete_char_backward", &[key::BACKSPACE, "shift+backspace"]),
            (
                "delete_char_forward",
                &[key::DELETE, "ctrl+d", "shift+delete"],
            ),
            ("delete_word_backward", &["ctrl+w", "alt+backspace"]),
            ("delete_word_forward", &["alt+d", "alt+delete"]),
            ("delete_line", &["ctrl+shift+k"]),
            ("delete_to_line_start", &["ctrl+u"]),
            ("delete_to_line_end", &["ctrl+k"]),
            // Text input
            ("insert_space", &["shift+space"]),
            // Without the Kitty protocol, Shift+Enter sends the same byte as Enter, and Ctrl+J is the key left to insert a newline
            ("new_line", &["shift+enter", "ctrl+j"]),
            ("submit", &[key::ENTER]),
            ("select_cancel", &[key::ESCAPE]),
            // Clipboard (leave to parent: ctrl+c is the conventional copy / abort
            // signal; the editor itself does not implement a selection model).
            ("copy", &["ctrl+c"]),
            // Kill ring
            ("yank", &["ctrl+y"]),
            ("yank_pop", &["alt+y"]),
            // Undo/Redo
            ("undo", &["ctrl+-"]),
            ("redo", &["ctrl+shift+z"]),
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

    /// An edit of the document that notifies a change when it made one.
    fn edit(&self, edit: Edit) {
        let changed = edit(&mut self.document.borrow_mut());
        if changed {
            self.notify_change();
        }
    }

    /// A cursor movement that invalidates the widget when the cursor moved.
    fn move_cursor(&self, movement: Edit) {
        let moved = movement(&mut self.document.borrow_mut());
        if moved {
            self.base.invalidate();
        }
    }

    fn notify_change(&self) {
        self.base.invalidate();
        if let Some(this) = self.base.this() {
            let text = self.get_text();
            self.base.dispatch(&mut ChangeEvent::new(this, text));
        }
    }

    /// `getPageSize()`.
    fn get_page_size(&self) -> i64 {
        if let Some(page_size) = self.viewport.borrow().get_page_size() {
            return i64::try_from(page_size).unwrap_or(i64::MAX);
        }

        let terminal_rows = self
            .base
            .get_context()
            .map_or(24, |context| context.get_terminal_rows());

        five_or_30_percent(terminal_rows)
    }
}

/// `max(5, (int) floor($terminalRows * 0.3))`, in floats as PHP computes it.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "PHP's int to float and (int) casts: a terminal's rows fit both ways"
)]
fn five_or_30_percent(terminal_rows: i64) -> i64 {
    ((terminal_rows as f64 * 0.3).floor() as i64).max(5)
}

impl Widget for EditorWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        let columns = context.get_columns();

        // Calculate max visible lines based on context height or terminal
        let min_visible_lines = self.min_visible_lines.get();
        let expanded = self.vertically_expanded.get() && context.get_rows() > 0;
        let mut max_display_rows = if expanded {
            (context.get_rows() - 2).max(5)
        } else {
            let terminal_rows = self
                .base
                .get_context()
                .map_or(24, |context| context.get_terminal_rows());
            five_or_30_percent(terminal_rows).max(min_visible_lines)
        };

        if let Some(max_visible_lines) = self.max_visible_lines.get() {
            max_display_rows = max_display_rows.min(max_visible_lines);
        }

        let max_display_rows = usize::try_from(max_display_rows).unwrap_or(0);
        let min_visible_lines = usize::try_from(min_visible_lines).unwrap_or(0);

        let document = self.document.borrow();

        // Compute viewport (adjusts scroll offset, returns visible range)
        let viewport = self.viewport.borrow_mut().compute_viewport(
            document.get_lines(),
            document.get_cursor_line(),
            max_display_rows,
            columns,
            expanded,
            min_visible_lines,
        );
        self.last_columns.set(columns);

        // Render content
        let this: &dyn Widget = self;
        let cursor_style = this.resolve_element("cursor");
        let frame_style = this.resolve_element("frame");

        Ok(self.editor_renderer.render(
            document.get_lines(),
            &viewport,
            document.get_cursor_line(),
            document.get_cursor_col(),
            columns,
            max_display_rows,
            expanded,
            self.focusable.is_focused(),
            cursor_style
                .get_cursor_shape()
                .unwrap_or(CursorShape::Block),
            &frame_style,
        ))
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }

    fn as_vertically_expandable(&self) -> Option<&dyn VerticallyExpandableInterface> {
        Some(self)
    }
}

impl FocusableInterface for EditorWidget {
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

impl VerticallyExpandableInterface for EditorWidget {
    fn expand_vertically(&self, expand: bool) {
        Self::expand_vertically(self, expand);
    }

    fn is_vertically_expanded(&self) -> bool {
        Self::is_vertically_expanded(self)
    }
}
