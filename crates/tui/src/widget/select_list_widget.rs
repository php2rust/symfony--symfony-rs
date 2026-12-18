//! `Symfony\Component\Tui\Widget\SelectListWidget`: a scrolling list of
//! items to pick one from, with keyboard navigation and a prefix filter.
//!
//! Upstream: symfony/tui Widget/SelectListWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent, the focus manager and the application, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::{
    AbstractWidget, FocusableInterface, FocusableTrait, InputCallback, KeybindingsTrait, Lines,
    Widget,
};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::event::{CancelEvent, SelectEvent, SelectionChangeEvent};
use crate::input::{Bindings, Keybindings, key};
use crate::php::trim;
use crate::render::RenderContext;

/// An item: `array{value: string, label: string, description?: string}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectItem {
    /// `value`.
    pub value: Vec<u8>,
    /// `label`.
    pub label: Vec<u8>,
    /// `description`.
    pub description: Option<Vec<u8>>,
}

impl SelectItem {
    /// `['value' => $value, 'label' => $label]`.
    #[must_use]
    pub fn new(value: impl Into<Vec<u8>>, label: impl Into<Vec<u8>>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
        }
    }

    /// The item with a `description`.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<Vec<u8>>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// `SelectListWidget`.
pub struct SelectListWidget {
    base: AbstractWidget,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    items: RefCell<Vec<SelectItem>>,
    filtered_items: RefCell<Vec<SelectItem>>,
    max_visible: i64,
    selected_index: Cell<usize>,
    selected: Cell<bool>,
}

/// The visible width of bytes, as an int.
fn width(bytes: &[u8]) -> i64 {
    i64::try_from(AnsiUtils::visible_width(bytes)).unwrap_or(i64::MAX)
}

/// A length or index, as an int.
fn int(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// An int index, at least 0.
fn index(n: i64) -> usize {
    usize::try_from(n.max(0)).unwrap_or(usize::MAX)
}

impl SelectListWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\SelectListWidget";

    /// `new SelectListWidget($items)`: 5 items visible.
    #[must_use]
    pub fn new(items: Vec<SelectItem>) -> Rc<Self> {
        Self::with(items, 5, None)
    }

    /// `new SelectListWidget($items, $maxVisible, $keybindings)`.
    #[must_use]
    pub fn with(
        items: Vec<SelectItem>,
        max_visible: i64,
        keybindings: Option<Rc<Keybindings>>,
    ) -> Rc<Self> {
        let widget = Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            filtered_items: RefCell::new(items.clone()),
            items: RefCell::new(items),
            max_visible,
            selected_index: Cell::new(0),
            selected: Cell::new(false),
        };
        if keybindings.is_some() {
            widget
                .keybindings
                .set_keybindings(&widget.base, keybindings);
        }

        AbstractWidget::share(widget)
    }

    /// `setItems()`.
    pub fn set_items(&self, items: Vec<SelectItem>) -> &Self {
        self.filtered_items.replace(items.clone());
        self.items.replace(items);
        self.selected_index.set(0);
        self.base.invalidate();
        self
    }

    /// `setFilter()`: the items whose value starts with the filter, case
    /// insensitively (ASCII, as `strtolower()`).
    pub fn set_filter(&self, filter: &[u8]) -> &Self {
        let filter = filter.to_ascii_lowercase();
        let filtered_items: Vec<SelectItem> = self
            .items
            .borrow()
            .iter()
            .filter(|item| item.value.to_ascii_lowercase().starts_with(&filter))
            .cloned()
            .collect();

        if *self.filtered_items.borrow() != filtered_items {
            self.filtered_items.replace(filtered_items);
            self.selected_index.set(0);
            self.base.invalidate();
        }
        self
    }

    /// `setSelectedIndex()`: clamped to the filtered items.
    pub fn set_selected_index(&self, index: i64) -> &Self {
        let last = int(self.filtered_items.borrow().len()) - 1;
        let index = usize::try_from(index.min(last).max(0)).unwrap_or(0);
        if self.selected_index.get() != index {
            self.selected_index.set(index);
            self.base.invalidate();
        }
        self
    }

    /// `getSelectedItem()`.
    #[must_use]
    pub fn get_selected_item(&self) -> Option<SelectItem> {
        self.filtered_items
            .borrow()
            .get(self.selected_index.get())
            .cloned()
    }

    /// `wasSelected()`.
    #[must_use]
    pub fn was_selected(&self) -> bool {
        self.selected.get()
    }

    /// `onSelect()`.
    pub fn on_select(&self, callback: impl Fn(&mut SelectEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `onCancel()`.
    pub fn on_cancel(&self, callback: impl Fn(&mut CancelEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `onSelectionChange()`.
    pub fn on_selection_change(
        &self,
        callback: impl Fn(&mut SelectionChangeEvent) + 'static,
    ) -> &Self {
        self.base.on(callback);
        self
    }

    /// `isFocused()`.
    #[must_use]
    pub fn is_focused(&self) -> bool {
        self.focusable.is_focused()
    }

    /// `setFocused()`.
    pub fn set_focused(&self, focused: bool) -> &Self {
        self.focusable.set_focused(&self.base, focused);
        self
    }

    /// `getKeybindings()`.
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

    /// `onInput()`.
    pub fn on_input(&self, callback: Option<InputCallback>) -> &Self {
        self.keybindings.on_input(callback);
        self
    }

    /// `handleInput()`.
    pub fn handle_input(&self, data: &[u8]) {
        if self.keybindings.input_handled(data) {
            return;
        }

        let kb = self.get_keybindings();
        let count = self.filtered_items.borrow().len();

        if count > 0 {
            let selected_index = self.selected_index.get();
            let max_visible = index(self.max_visible);

            // Up - wrap to bottom when at top
            if kb.matches(data, "select_up") {
                self.selected_index.set(if selected_index == 0 {
                    count - 1
                } else {
                    selected_index - 1
                });
                self.notify_selection_change();
                return;
            }

            // Down - wrap to top when at bottom
            if kb.matches(data, "select_down") {
                self.selected_index.set(if selected_index == count - 1 {
                    0
                } else {
                    selected_index + 1
                });
                self.notify_selection_change();
                return;
            }

            if kb.matches(data, "select_page_up") || kb.matches(data, "cursor_left") {
                self.selected_index
                    .set(index(int(selected_index) - self.max_visible));
                self.notify_selection_change();
                return;
            }

            if kb.matches(data, "select_page_down") || kb.matches(data, "cursor_right") {
                self.selected_index
                    .set((count - 1).min(selected_index.saturating_add(max_visible)));
                self.notify_selection_change();
                return;
            }

            // Confirm selection
            if kb.matches(data, "select_confirm") {
                self.confirm_selection();
                return;
            }
        }

        // Cancel
        if kb.matches(data, "select_cancel") {
            self.selected.set(false);
            if let Some(this) = self.base.this() {
                self.base.dispatch(&mut CancelEvent::new(this));
            }
        }
    }

    /// `getDefaultKeybindings()`.
    #[must_use]
    pub fn get_default_keybindings() -> Bindings {
        let bindings: [(&str, &[&str]); 8] = [
            ("select_up", &[key::UP]),
            ("select_down", &[key::DOWN]),
            ("select_page_up", &[key::PAGE_UP]),
            ("select_page_down", &[key::PAGE_DOWN]),
            ("select_confirm", &[key::ENTER]),
            ("select_cancel", &[key::ESCAPE, "ctrl+c"]),
            ("cursor_left", &[key::LEFT, "ctrl+b"]),
            ("cursor_right", &[key::RIGHT, "ctrl+f"]),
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

    fn this(&self) -> &dyn Widget {
        self
    }

    fn render_item(
        &self,
        item: &SelectItem,
        is_selected: bool,
        description: Option<&[u8]>,
        columns: i64,
        label_column_width: i64,
    ) -> Vec<u8> {
        let display_value = to_single_line(&item.label);
        let aligned_width = label_column_width + 2;

        if is_selected {
            let prefix = "→ ".as_bytes();
            // The arrow is three bytes wide and one column wide; every
            // budget here is in columns.
            let prefix_width = width(prefix);
            let selected_style = self.this().resolve_element("selected");

            if let Some(description) = description
                && columns > 40
            {
                let max_value_columns = label_column_width.min(columns - prefix_width - 4);
                let truncated_value =
                    AnsiUtils::truncate_to_width(&display_value, max_value_columns, b"", false);
                let spacing = spaces((aligned_width - width(&truncated_value)).max(1));
                let description_start = prefix_width + width(&truncated_value) + int(spacing.len());
                let remaining_columns = columns - description_start - 2;

                if remaining_columns > 10 {
                    let truncated_desc =
                        AnsiUtils::truncate_to_width(description, remaining_columns, b"", false);
                    return selected_style
                        .apply(&[prefix, &truncated_value, &spacing, &truncated_desc].concat());
                }
            }

            return selected_style
                .apply(&[prefix, &fit_label(&display_value, columns - prefix_width)].concat());
        }

        // Non-selected item
        let prefix: &[u8] = b"  ";
        let prefix_width = width(prefix);

        if let Some(description) = description
            && columns > 40
        {
            let max_value_columns = label_column_width.min(columns - prefix_width - 4);
            let truncated_value =
                AnsiUtils::truncate_to_width(&display_value, max_value_columns, b"", false);
            let spacing = spaces((aligned_width - width(&truncated_value)).max(1));
            let description_start = prefix_width + width(&truncated_value) + int(spacing.len());
            let remaining_columns = columns - description_start - 2;

            if remaining_columns > 10 {
                let truncated_desc =
                    AnsiUtils::truncate_to_width(description, remaining_columns, b"", false);
                let label_text = self.this().apply_element("label", &truncated_value);
                let desc_text = self.this().apply_element(
                    "description",
                    &[spacing.as_slice(), &truncated_desc].concat(),
                );
                return [prefix, &label_text, &desc_text].concat();
            }
        }

        [prefix, &fit_label(&display_value, columns - prefix_width)].concat()
    }

    fn confirm_selection(&self) {
        self.selected.set(true);
        if let Some(selected_item) = self.get_selected_item()
            && let Some(this) = self.base.this()
        {
            self.base
                .dispatch(&mut SelectEvent::new(this, selected_item));
        }
    }

    fn notify_selection_change(&self) {
        self.base.invalidate();
        if let Some(selected_item) = self.get_selected_item()
            && let Some(this) = self.base.this()
        {
            self.base
                .dispatch(&mut SelectionChangeEvent::new(this, selected_item));
        }
    }
}

impl Widget for SelectListWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        let columns = context.get_columns();
        let mut lines = Vec::new();
        let filtered_items = self.filtered_items.borrow().clone();

        // No items match filter
        if filtered_items.is_empty() {
            let line = self
                .this()
                .apply_element("no-match", b"  No matching items");
            lines.push(AnsiUtils::truncate_to_width(&line, columns, b"", false));
            return Ok(lines);
        }

        let count = int(filtered_items.len());
        let selected_index = int(self.selected_index.get());

        // Calculate visible range with scrolling
        let start_index = (selected_index - self.max_visible.div_euclid(2))
            .min(count - self.max_visible)
            .max(0);
        let end_index = (start_index + self.max_visible).min(count);

        // Compute max label width from visible items for alignment
        let visible = &filtered_items[index(start_index)..index(end_index.max(start_index))];
        let max_label_width = visible
            .iter()
            .map(|item| width(&to_single_line(&item.label)))
            .max()
            .unwrap_or(0);
        let label_column_width = max_label_width.min(30);

        // Render visible items
        for (offset, item) in visible.iter().enumerate() {
            let is_selected = start_index + int(offset) == selected_index;
            let description = item
                .description
                .as_ref()
                .map(|description| trim(&to_single_line(description)).to_vec());
            let line = self.render_item(
                item,
                is_selected,
                description.as_deref(),
                columns,
                label_column_width,
            );
            // renderItem() budgets the label against the columns left after
            // its prefix, but the prefix itself is emitted unconditionally
            // and is wider than the widget once the pane gets narrow enough.
            lines.push(AnsiUtils::truncate_to_width(&line, columns, b"", false));
        }

        // Add scroll indicator if needed
        if start_index > 0 || end_index < count {
            let scroll_text = format!("  ({}/{})", selected_index + 1, count);
            let line = self.this().apply_element(
                "scroll-info",
                &AnsiUtils::truncate_to_width(scroll_text.as_bytes(), columns - 2, b"", false),
            );
            lines.push(line);
        }

        Ok(lines)
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }
}

impl FocusableInterface for SelectListWidget {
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
}

/// `str_repeat(' ', $count)`.
fn spaces(count: i64) -> Vec<u8> {
    vec![b' '; index(count)]
}

/// `fitLabel()`.
fn fit_label(label: &[u8], columns: i64) -> Vec<u8> {
    if width(label) <= columns {
        label.to_vec()
    } else {
        AnsiUtils::truncate_to_width(label, columns - 2, b"", false)
    }
}

/// `preg_replace('/[\r\n]+/', ' ', $text)`.
fn to_single_line(text: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(text.len());
    let mut in_break = false;
    for &b in text {
        if b == b'\r' || b == b'\n' {
            if !in_break {
                result.push(b' ');
                in_break = true;
            }
        } else {
            result.push(b);
            in_break = false;
        }
    }
    result
}
