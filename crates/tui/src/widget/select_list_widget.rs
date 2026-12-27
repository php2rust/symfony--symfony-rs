//! `Symfony\Component\Tui\Widget\SelectListWidget`: a scrolling list of
//! items to pick from, with keyboard navigation and a prefix filter. In
//! multiselect mode, Space toggles the highlighted item and Enter confirms
//! all checked items.
//!
//! An item's `label`, `description` and `value` are rendered to the
//! terminal as they are: never pass untrusted bytes here without
//! `string_utils::strip_control_bytes()`.
//!
//! Upstream: symfony/tui Widget/SelectListWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent, the focus manager and the application, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::focusable_interface::forward_focusable;
use super::keybindings_trait::{KeybindingLabels, KeybindingsTrait, bindings};
use super::{
    AbstractWidget, FocusableInterface, FocusableTrait, Lines, VerticallyExpandableInterface,
    Widget,
};
use crate::Result;
use crate::ansi::text_wrapper::TextWrapper;
use crate::ansi::{AnsiCodeTracker, AnsiUtils};
use crate::event::{
    CancelEvent, MultiSelectEvent, SelectEvent, SelectionChangeEvent, SelectionToggleEvent,
};
use crate::input::{Bindings, Keybindings, key};
use crate::php::{to_single_line, trim};
use crate::render::RenderContext;
use crate::style::Style;

/// An item: `array{value: string, label: string, description?: string,
/// checked?: bool}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectItem {
    /// `value`.
    pub value: Vec<u8>,
    /// `label`.
    pub label: Vec<u8>,
    /// `description`.
    pub description: Option<Vec<u8>>,
    /// `checked`: whether a multiselect list has the item selected.
    pub checked: Option<bool>,
}

impl SelectItem {
    /// `['value' => $value, 'label' => $label]`.
    #[must_use]
    pub fn new(value: impl Into<Vec<u8>>, label: impl Into<Vec<u8>>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            checked: None,
        }
    }

    /// The item with a `description`.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<Vec<u8>>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The item with a `checked` state.
    #[must_use]
    pub const fn with_checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// `$item['checked'] ?? false`.
    #[must_use]
    pub fn is_checked(&self) -> bool {
        self.checked == Some(true)
    }
}

/// `SelectListWidget`.
pub struct SelectListWidget {
    base: AbstractWidget,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    items: RefCell<Vec<SelectItem>>,
    /// The indexes of the items the filter keeps.
    filtered_item_indices: RefCell<Vec<usize>>,
    max_visible: i64,
    multiselect: bool,
    selected_index: Cell<usize>,
    selected: Cell<bool>,
    vertically_expanded: Cell<bool>,
    /// The items `[start, end)` shown by the last render.
    last_window: Cell<(usize, usize)>,
    /// The columns and rows of the last render, 0 before it.
    last_render_size: Cell<(i64, i64)>,
}

/// The items that fit the rows of a render.
struct Window {
    lines: Lines,
    start: usize,
    end: usize,
    /// Whether a row is left for the scroll indicator.
    indicator_room: bool,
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
        Self::with(items, 5, false, None)
    }

    /// `new SelectListWidget($items, $maxVisible, $multiselect,
    /// $keybindings)`.
    #[must_use]
    pub fn with(
        items: Vec<SelectItem>,
        max_visible: i64,
        multiselect: bool,
        keybindings: Option<Rc<Keybindings>>,
    ) -> Rc<Self> {
        let widget = Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            filtered_item_indices: RefCell::new((0..items.len()).collect()),
            items: RefCell::new(items),
            max_visible,
            multiselect,
            selected_index: Cell::new(0),
            selected: Cell::new(false),
            vertically_expanded: Cell::new(false),
            last_window: Cell::new((0, 0)),
            last_render_size: Cell::new((0, 0)),
        };
        if keybindings.is_some() {
            widget
                .keybindings
                .set_keybindings(&widget.base, keybindings);
        }

        AbstractWidget::share(widget)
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

    /// `setItems()`.
    pub fn set_items(&self, items: Vec<SelectItem>) -> &Self {
        self.filtered_item_indices
            .replace((0..items.len()).collect());
        self.items.replace(items);
        self.selected_index.set(0);
        self.invalidate_fitted_window();
        self.base.invalidate();
        self
    }

    /// `setFilter()`: the items whose value starts with the filter, case
    /// insensitively (ASCII, as `strtolower()`).
    pub fn set_filter(&self, filter: &[u8]) -> &Self {
        let filter = filter.to_ascii_lowercase();
        let filtered_item_indices: Vec<usize> = self
            .items
            .borrow()
            .iter()
            .enumerate()
            .filter(|(_, item)| item.value.to_ascii_lowercase().starts_with(&filter))
            .map(|(index, _)| index)
            .collect();

        if *self.filtered_item_indices.borrow() != filtered_item_indices {
            self.filtered_item_indices.replace(filtered_item_indices);
            self.selected_index.set(0);
            self.invalidate_fitted_window();
            self.base.invalidate();
        }
        self
    }

    /// `setSelectedIndex()`: clamped to the filtered items.
    pub fn set_selected_index(&self, index: i64) -> &Self {
        let last = int(self.filtered_item_indices.borrow().len()) - 1;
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
        self.get_filtered_item(self.selected_index.get())
    }

    /// `getSelectedItems()`: the checked items of a multiselect list.
    #[must_use]
    pub fn get_selected_items(&self) -> Vec<SelectItem> {
        if !self.multiselect {
            return Vec::new();
        }

        self.items
            .borrow()
            .iter()
            .filter(|item| item.is_checked())
            .cloned()
            .collect()
    }

    fn get_filtered_item(&self, index: usize) -> Option<SelectItem> {
        let item_index = self.filtered_item_indices.borrow().get(index).copied()?;
        self.items.borrow().get(item_index).cloned()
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

    /// `onMultiSelect()`.
    pub fn on_multi_select(&self, callback: impl Fn(&mut MultiSelectEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `onSelectionToggle()`.
    pub fn on_selection_toggle(
        &self,
        callback: impl Fn(&mut SelectionToggleEvent) + 'static,
    ) -> &Self {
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

    /// `getKeybindingLabels()`: the toggle is left out without
    /// multiselect.
    #[must_use]
    pub fn get_keybinding_labels(&self) -> KeybindingLabels {
        if let Some(labels) = self.keybindings.get_keybinding_labels() {
            return labels;
        }

        [
            ("select_down", "Down"),
            ("select_up", "Up"),
            ("select_page_down", "Page Down"),
            ("select_page_up", "Page Up"),
            ("choice_toggle", "Toggle"),
            ("select_confirm", "Select"),
            ("select_cancel", "Cancel"),
        ]
        .into_iter()
        .filter(|&(action, _)| self.multiselect || action != "choice_toggle")
        .map(|(action, label)| (action.to_owned(), label.to_owned()))
        .collect()
    }

    /// `handleInput()`.
    pub fn handle_input(&self, data: &[u8]) {
        if self.keybindings.input_handled(data) {
            return;
        }

        let kb = self.get_keybindings();
        let count = self.filtered_item_indices.borrow().len();

        if count > 0 {
            let selected_index = self.selected_index.get();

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
                self.selected_index.set(self.page_to_index(false));
                self.notify_selection_change();
                return;
            }

            if kb.matches(data, "select_page_down") || kb.matches(data, "cursor_right") {
                self.selected_index.set(self.page_to_index(true));
                self.notify_selection_change();
                return;
            }

            if self.multiselect && kb.matches(data, "choice_toggle") {
                self.toggle_current_item();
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
        bindings(&[
            ("select_up", &[key::UP]),
            ("select_down", &[key::DOWN]),
            ("select_page_up", &[key::PAGE_UP]),
            ("select_page_down", &[key::PAGE_DOWN]),
            ("select_confirm", &[key::ENTER]),
            ("select_cancel", &[key::ESCAPE, "ctrl+c"]),
            ("cursor_left", &[key::LEFT, "ctrl+b"]),
            ("cursor_right", &[key::RIGHT, "ctrl+f"]),
            ("choice_toggle", &[key::SPACE]),
        ])
    }

    fn this(&self) -> &dyn Widget {
        self
    }

    /// Render the logical window as physical rows fitted to the context.
    ///
    /// Wrapped items consume a variable number of rows, so trailing items
    /// are dropped and leading items are trimmed until the selected item
    /// fits inside the budget; a selected item taller than the budget is
    /// clamped to its first rows. One row is reserved for the scroll
    /// indicator only when items actually fall outside the fitted window,
    /// so a window that fits exactly renders without an indicator.
    ///
    /// A one-row viewport has no room next to the selection, so the
    /// indicator is suppressed and its row goes to the selected label.
    fn render_window(&self, columns: i64, context_rows: i64) -> Window {
        let items: Vec<SelectItem> = {
            let items = self.items.borrow();
            self.filtered_item_indices
                .borrow()
                .iter()
                .filter_map(|&index| items.get(index).cloned())
                .collect()
        };
        let total = int(items.len());
        let selected_index = self.selected_index.get();

        let start_index = (int(selected_index) - self.max_visible.div_euclid(2))
            .min(total - self.max_visible)
            .max(0);
        let end_index = (start_index + self.max_visible).min(total);
        let start_index = index(start_index);
        let end_index = index(end_index).max(start_index);

        let label_column_width = items[start_index..end_index]
            .iter()
            .map(|item| width(&item.label))
            .max()
            .unwrap_or(0)
            .min(30);

        let rows: Vec<Lines> = (start_index..end_index)
            .map(|i| {
                self.render_item_rows(&items[i], i == selected_index, columns, label_column_width)
            })
            .collect();
        let row_counts: Vec<i64> = rows.iter().map(|rows| int(rows.len())).collect();
        let fit = |budget: i64| fit_window(&row_counts, selected_index - start_index, budget);

        let (mut start, mut end, mut clamp) = fit(context_rows.max(1));
        let indicator_room = context_rows >= 2;
        if indicator_room && (start_index + start > 0 || int(start_index + end) < total) {
            // Something scrolled out, so one row goes to the indicator.
            (start, end, clamp) = fit((context_rows - 1).max(1));
        }

        let mut lines = Vec::new();
        for (i, rows) in rows[start..end].iter().enumerate() {
            let shown = if i == 0 {
                rows.len().saturating_sub(index(clamp))
            } else {
                rows.len()
            };
            // The prefix is wider than very narrow widgets, so clamp every
            // physical row to the pane width.
            lines.extend(
                rows[..shown]
                    .iter()
                    .map(|row| AnsiUtils::truncate_to_width(row, columns, b"", false)),
            );
        }

        Window {
            lines,
            start: start_index + start,
            end: start_index + end,
            indicator_room,
        }
    }

    /// Render one item with label and description wrapped independently in
    /// their side-by-side columns. Continuation rows keep the arrow only on
    /// the first physical row and align under each column.
    fn render_item_rows(
        &self,
        item: &SelectItem,
        is_selected: bool,
        columns: i64,
        label_column_width: i64,
    ) -> Lines {
        let description = item
            .description
            .as_ref()
            .map(|description| trim(&to_single_line(description)).to_vec());
        let checkbox = match (self.multiselect, item.is_checked()) {
            (false, _) => "",
            (true, true) => "[x] ",
            (true, false) => "[ ] ",
        };
        let prefix = format!("{}{checkbox}", if is_selected { "→ " } else { "  " }).into_bytes();
        // The arrow is three bytes wide and one column wide; every budget
        // here is in columns.
        let prefix_width = width(&prefix);
        let selected_style = is_selected.then(|| self.this().resolve_element("selected"));
        let selected_style = selected_style.as_deref();

        // Keep the side-by-side layout when there is room for a description
        // column; otherwise fall back to a full-width label.
        let mut label_width = label_column_width.min(columns - prefix_width - 4).max(1);
        let mut aligned_width = label_width + 2;
        let description_width = columns - (prefix_width + aligned_width) - 2;

        let description_rows = match description {
            Some(description) if columns > 40 && description_width > 10 => {
                TextWrapper::wrap_text_with_ansi(&description, description_width)
            }
            _ => {
                // A label that fits stays on one row, a longer one wraps two
                // columns short of the edge
                let room = columns - prefix_width;
                label_width = if width(&item.label) <= room {
                    room
                } else {
                    room - 2
                }
                .max(1);
                aligned_width = 0;
                Vec::new()
            }
        };

        let label_rows = TextWrapper::wrap_text_with_ansi(&item.label, label_width);

        (0..label_rows.len().max(description_rows.len()))
            .map(|i| {
                let label_row = label_rows.get(i).map_or(&[][..], Vec::as_slice);
                let description_row = description_rows.get(i).map_or(&[][..], Vec::as_slice);
                let row_prefix = if i == 0 {
                    prefix.clone()
                } else {
                    spaces(prefix_width)
                };
                let label_content = if selected_style.is_some() {
                    label_row.to_vec()
                } else {
                    self.this().apply_element("label", label_row)
                };
                let label_boundary = field_style_boundary(&label_content, selected_style);
                let mut row = [row_prefix, label_content, label_boundary].concat();

                if description_row.is_empty() {
                    return match selected_style {
                        Some(selected_style) => selected_style.apply(&row),
                        None => row,
                    };
                }

                // Pad to the shared label column so descriptions stay
                // aligned across items.
                row.extend(spaces((aligned_width - width(label_row)).max(1)));

                if let Some(selected_style) = selected_style {
                    row.extend_from_slice(description_row);
                    row.extend(field_style_boundary(&row, Some(selected_style)));

                    return selected_style.apply(&row);
                }

                // Keep the inter-column gap outside the description style so
                // the gray color does not paint the alignment spaces.
                row.extend(self.this().apply_element("description", description_row));
                row.extend(field_style_boundary(&row, None));

                row
            })
            .collect()
    }

    /// Move the selection to the first item after the fitted window (page
    /// down) or the last item before it (page up). Fall back to
    /// `max_visible` steps before the first render. Clamp at the ends.
    fn page_to_index(&self, down: bool) -> usize {
        let last = self.filtered_item_indices.borrow().len().saturating_sub(1);
        if last == 0 {
            return 0;
        }

        self.ensure_fitted_window();

        let (start, end) = self.last_window.get();
        if end > start {
            return if down { end } else { start.saturating_sub(1) }.min(last);
        }

        let step = index(self.max_visible.max(1));
        let selected_index = self.selected_index.get();
        if down {
            selected_index.saturating_add(step).min(last)
        } else {
            selected_index.saturating_sub(step)
        }
    }

    /// Drop the fitted window so the next page action rebuilds it for the
    /// current items and selection.
    fn invalidate_fitted_window(&self) {
        self.last_window.set((0, 0));
    }

    /// Rebuild the fitted window from the last rendered viewport when it is
    /// missing or no longer covers the current selection.
    fn ensure_fitted_window(&self) {
        let total = self.filtered_item_indices.borrow().len();
        if total == 0 {
            self.invalidate_fitted_window();

            return;
        }

        self.selected_index
            .set(self.selected_index.get().min(total - 1));

        let (start, end) = self.last_window.get();
        let (columns, rows) = self.last_render_size.get();
        if columns <= 0 || rows <= 0 {
            self.invalidate_fitted_window();

            return;
        }
        if end > start && end <= total && (start..end).contains(&self.selected_index.get()) {
            return;
        }

        let window = self.render_window(columns, rows);
        self.last_window.set((window.start, window.end));
    }

    fn toggle_current_item(&self) {
        let Some(item_index) = self
            .filtered_item_indices
            .borrow()
            .get(self.selected_index.get())
            .copied()
        else {
            return;
        };

        let item = {
            let mut items = self.items.borrow_mut();
            let Some(item) = items.get_mut(item_index) else {
                return;
            };
            item.checked = Some(!item.is_checked());
            item.clone()
        };

        self.base.invalidate();
        if let Some(this) = self.base.this() {
            let checked = item.is_checked();
            self.base.dispatch(&mut SelectionToggleEvent::new(
                this,
                item,
                checked,
                self.get_selected_items(),
            ));
        }
    }

    fn confirm_selection(&self) {
        self.selected.set(true);

        if self.multiselect {
            if let Some(this) = self.base.this() {
                self.base
                    .dispatch(&mut MultiSelectEvent::new(this, self.get_selected_items()));
            }

            return;
        }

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
        self.last_render_size
            .set((columns.max(1), context.get_rows().max(1)));
        let count = self.filtered_item_indices.borrow().len();

        // No items match filter
        if count == 0 {
            let line = self
                .this()
                .apply_element("no-match", b"  No matching items");
            return Ok(vec![AnsiUtils::truncate_to_width(
                &line, columns, b"", false,
            )]);
        }

        // Items may wrap across several physical rows, so fit the logical
        // window against the context rows before emitting anything.
        let window = self.render_window(columns, context.get_rows());
        self.last_window.set((window.start, window.end));
        let mut lines = window.lines;

        // Add scroll indicator if needed
        if window.indicator_room && (window.start > 0 || window.end < count) {
            let scroll_text = format!("  ({}/{count})", self.selected_index.get() + 1);
            let line = self.this().apply_element(
                "scroll-info",
                &AnsiUtils::truncate_to_width(scroll_text.as_bytes(), columns - 2, b"", false),
            );
            lines.push(line);
        }

        Ok(lines)
    }

    fn as_vertically_expandable(&self) -> Option<&dyn VerticallyExpandableInterface> {
        Some(self)
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }
}

impl VerticallyExpandableInterface for SelectListWidget {
    fn expand_vertically(&self, expand: bool) {
        Self::expand_vertically(self, expand);
    }

    fn is_vertically_expanded(&self) -> bool {
        Self::is_vertically_expanded(self)
    }
}

forward_focusable!(SelectListWidget);

/// `str_repeat(' ', $count)`.
fn spaces(count: i64) -> Vec<u8> {
    vec![b' '; index(count)]
}

/// The items `[start, end)` whose rows fit the budget with the selected one
/// in view, and the rows by which the selected item alone exceeds it.
fn fit_window(row_counts: &[i64], selected: usize, budget: i64) -> (usize, usize, i64) {
    // Keep every item through the selection first, then drop trailing items
    // once the budget is spent.
    let mut end = row_counts.len();
    let mut used = 0;
    for (i, rows) in row_counts.iter().enumerate() {
        if i > selected && used + rows > budget {
            end = i;
            break;
        }
        used += rows;
    }

    // Trim leading items while they push the selection out of view.
    let mut start = 0;
    while start < selected && used > budget {
        used -= row_counts[start];
        start += 1;
    }

    // After reclaiming rows from leading items, try trailing items that were
    // dropped before that trim.
    while let Some(rows) = row_counts.get(end)
        && used + rows <= budget
    {
        used += rows;
        end += 1;
    }

    // The selected item alone exceeds the budget: clamp it to its first rows
    // so the arrow and the label start stay visible.
    (start, end, (used - budget).max(0))
}

/// Close the styles a fragment leaves open and restore the enclosing
/// selected style when there is one. `Style::apply()` applies the selected
/// background again after full resets.
fn field_style_boundary(text: &[u8], selected_style: Option<&Style>) -> Vec<u8> {
    if !text.contains(&0x1b) {
        return Vec::new();
    }

    let mut tracker = AnsiCodeTracker::new();
    tracker.process_text(text);
    if !tracker.has_active_codes() {
        return Vec::new();
    }

    let mut boundary = b"\x1b[0m".to_vec();
    if let Some(selected_style) = selected_style {
        boundary.extend_from_slice(selected_style.get_ansi_restore().as_bytes());
    }

    boundary
}
