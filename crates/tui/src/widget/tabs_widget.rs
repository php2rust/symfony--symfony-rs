//! `Symfony\Component\Tui\Widget\TabsWidget`: a tab container with headers
//! above, below, or beside the active content.
//!
//! Only the active tab's content is attached to the widget tree; inactive
//! tabs are detached so they are fully disabled (focus, input).
//!
//! Upstream: symfony/tui Widget/TabsWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent, the focus manager and the application, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::focusable_interface::forward_focusable;
use super::keybindings_trait::{KeybindingLabels, bindings};
use super::{
    AbstractWidget, FocusableInterface, FocusableTrait, KeybindingsTrait, Lines, ParentInterface,
    TabItem, TabPosition, Widget, WidgetContainerInterface, WidgetContext, WidgetRef, same_widget,
};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::event::TabChangeEvent;
use crate::focus::FocusManager;
use crate::input::{Bindings, Keybindings, key};
use crate::php::to_single_line;
use crate::render::RenderContext;

/// The rows of a vertical tab header: top border, label, bottom border.
const HEADER_ROWS: i64 = 3;

/// The characters that join a horizontal header to the content separator.
struct HorizontalChars {
    outer_left: &'static str,
    outer_right: &'static str,
    inner_left: &'static str,
    inner_right: &'static str,
    junction: &'static str,
}

/// `HORIZONTAL_BORDER_CHARS`.
const fn horizontal_chars(at_bottom: bool) -> HorizontalChars {
    if at_bottom {
        HorizontalChars {
            outer_left: "╰",
            outer_right: "╯",
            inner_left: "┐",
            inner_right: "┌",
            junction: "┬",
        }
    } else {
        HorizontalChars {
            outer_left: "╭",
            outer_right: "╮",
            inner_left: "┘",
            inner_right: "└",
            junction: "┴",
        }
    }
}

/// The characters that join a vertical header to the line beside the
/// content.
struct VerticalChars {
    outer_top: &'static str,
    outer_bottom: &'static str,
    inner_cross: &'static str,
    inner_up: &'static str,
    inner_down: &'static str,
}

/// `VERTICAL_BORDER_CHARS`.
const fn vertical_chars(at_right: bool) -> VerticalChars {
    if at_right {
        VerticalChars {
            outer_top: "╮",
            outer_bottom: "╯",
            inner_cross: "├",
            inner_up: "└",
            inner_down: "┌",
        }
    } else {
        VerticalChars {
            outer_top: "╭",
            outer_bottom: "╰",
            inner_cross: "┤",
            inner_up: "┘",
            inner_down: "┐",
        }
    }
}

/// The three rows of a horizontal tab header.
struct Segment {
    top: Vec<u8>,
    middle: Vec<u8>,
    bottom: Vec<u8>,
}

/// `TabsWidget`.
pub struct TabsWidget {
    base: AbstractWidget,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    tabs: RefCell<Vec<TabItem>>,
    position: Cell<TabPosition>,
    active_index: Cell<usize>,
    active_focusable_content: RefCell<Option<WidgetRef>>,
    focus_content_on_switch: Cell<bool>,
}

impl TabsWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\TabsWidget";

    /// `new TabsWidget($tabs)`: the headers at the top.
    #[must_use]
    pub fn new(tabs: Vec<TabItem>) -> Rc<Self> {
        Self::with(tabs, TabPosition::Top, None)
    }

    /// `new TabsWidget($tabs, $position, $keybindings)`.
    #[must_use]
    pub fn with(
        tabs: Vec<TabItem>,
        position: TabPosition,
        keybindings: Option<Rc<Keybindings>>,
    ) -> Rc<Self> {
        let first_content = tabs.first().map(TabItem::get_content);
        let widget = AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            tabs: RefCell::new(tabs),
            position: Cell::new(position),
            active_index: Cell::new(0),
            active_focusable_content: RefCell::new(None),
            focus_content_on_switch: Cell::new(false),
        });
        if let Some(first_content) = first_content {
            widget.base.attach_child(&first_content);
        }
        if keybindings.is_some() {
            widget.set_keybindings(keybindings);
        }

        widget
    }

    /// Add a child widget as a new tab.
    ///
    /// The tab id is taken from the widget's id and the tab label from the
    /// widget's label; both fall back to a generated `tab_N` identifier.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the container keeps the widget, as PHP's add()"
    )]
    pub fn add(&self, widget: WidgetRef) -> &Self {
        let tab_count = self.tabs.borrow().len();
        let id = widget.base().get_id().unwrap_or_else(|| {
            let mut n = tab_count;
            loop {
                let id = format!("tab_{n}");
                if self.tabs.borrow().iter().all(|tab| tab.get_id() != id) {
                    break id;
                }
                n += 1;
            }
        });
        let label = widget.base().get_label().unwrap_or_else(|| id.clone());

        self.tabs
            .borrow_mut()
            .push(TabItem::new(id, label, Rc::clone(&widget)));

        if tab_count == 0 {
            self.activate(&widget);
        }

        self.base.invalidate();

        self
    }

    /// Remove the tab of a widget; when it was active, a neighbor becomes
    /// active.
    pub fn remove(&self, widget: &WidgetRef) -> &Self {
        let Some(i) = self
            .tabs
            .borrow()
            .iter()
            .position(|tab| same_widget(&tab.get_content(), widget))
        else {
            return self;
        };

        let was_active = i == self.active_index.get();
        let focus_manager = self.focus_manager().filter(|focus_manager| {
            was_active && is_widget_contained_in(focus_manager.get_focus().as_ref(), widget)
        });

        if was_active {
            self.base.detach_child(widget);
        }

        let tab = self.tabs.borrow_mut().remove(i);
        let tab_count = self.tabs.borrow().len();

        if !was_active && i < self.active_index.get() {
            self.active_index.set(self.active_index.get() - 1);
        } else if self.active_index.get() >= tab_count {
            self.active_index.set(tab_count.saturating_sub(1));
        }

        let new_active = if was_active { self.active_tab() } else { None };
        if let Some(new_active) = &new_active {
            self.activate(&new_active.get_content());
        } else if tab_count == 0 {
            self.active_focusable_content.replace(None);
        }

        if let Some(focus_manager) = focus_manager {
            self.refocus_after_switch(&focus_manager);
        }

        if new_active.is_some() {
            self.dispatch_tab_change(i, &tab);
        }

        self.base.invalidate();

        self
    }

    /// Remove every tab.
    pub fn clear(&self) -> &Self {
        let mut focus_manager = None;
        if let Some(active_tab) = self.active_tab() {
            let active_content = active_tab.get_content();
            focus_manager = self.focus_manager().filter(|focus_manager| {
                is_widget_contained_in(focus_manager.get_focus().as_ref(), &active_content)
            });

            self.base.detach_child(&active_content);
        }

        self.tabs.borrow_mut().clear();
        self.active_index.set(0);
        self.active_focusable_content.replace(None);

        if let Some(focus_manager) = focus_manager {
            self.refocus_after_switch(&focus_manager);
        }

        self.base.invalidate();

        self
    }

    /// `setPosition()`.
    pub fn set_position(&self, position: TabPosition) -> &Self {
        if self.position.get() != position {
            self.position.set(position);
            self.base.invalidate();
        }
        self
    }

    /// `setFocusContentOnSwitch()`: whether the focus goes to the new
    /// content instead of the tabs when the focused content is switched.
    pub fn set_focus_content_on_switch(&self, focus_content_on_switch: bool) -> &Self {
        if self.focus_content_on_switch.get() != focus_content_on_switch {
            self.focus_content_on_switch.set(focus_content_on_switch);
            self.base.invalidate();
        }
        self
    }

    /// `getActiveTabIndex()`.
    #[must_use]
    pub fn get_active_tab_index(&self) -> i64 {
        int(self.active_index.get())
    }

    /// `getActiveTabId()`.
    #[must_use]
    pub fn get_active_tab_id(&self) -> Option<String> {
        self.active_tab().map(|tab| tab.get_id().to_owned())
    }

    /// `getTabs()`.
    #[must_use]
    pub fn get_tabs(&self) -> Vec<TabItem> {
        self.tabs.borrow().clone()
    }

    /// `setActiveTab()`: clamped to the tabs.
    pub fn set_active_tab(&self, index: i64) -> &Self {
        let Some(previous_tab) = self.active_tab() else {
            return self;
        };

        let last = self.tabs.borrow().len() - 1;
        let index = usize::try_from(index.max(0))
            .unwrap_or(usize::MAX)
            .min(last);
        let previous_index = self.active_index.get();

        if index == previous_index {
            return self;
        }

        let previous_content = previous_tab.get_content();
        let focus_manager = self.focus_manager();
        let focused_before = focus_manager
            .as_ref()
            .and_then(|focus_manager| focus_manager.get_focus());

        self.base.detach_child(&previous_content);

        self.active_index.set(index);
        if let Some(active_tab) = self.active_tab() {
            self.activate(&active_tab.get_content());
        }

        if let Some(focus_manager) = focus_manager
            && is_widget_contained_in(focused_before.as_ref(), &previous_content)
        {
            self.refocus_after_switch(&focus_manager);
        }

        self.dispatch_tab_change(previous_index, &previous_tab);
        self.base.invalidate();

        self
    }

    /// `onTabChange()`.
    pub fn on_tab_change(&self, callback: impl Fn(&mut TabChangeEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `all()`: the content of the active tab.
    #[must_use]
    pub fn all(&self) -> Vec<WidgetRef> {
        self.active_tab()
            .map(|tab| tab.get_content())
            .into_iter()
            .collect()
    }

    /// `handleInput()`.
    pub fn handle_input(&self, data: &[u8]) {
        if self.keybindings.input_handled(data) {
            return;
        }

        if self.tabs.borrow().is_empty() {
            return;
        }

        let kb = self.get_keybindings();
        let (previous, next) = if self.is_horizontal() {
            ("cursor_left", "cursor_right")
        } else {
            ("select_up", "select_down")
        };

        // In upstream's order: the tab keys come before the cursor keys
        for (action, forward) in [
            ("tab_next", true),
            ("tab_previous", false),
            (previous, false),
            (next, true),
        ] {
            if kb.matches(data, action) {
                self.switch_tab(forward);

                return;
            }
        }

        if kb.matches(data, "select_confirm") {
            let content = self.active_focusable_content.borrow().clone();
            if let (Some(content), Some(focus_manager)) = (content, self.focus_manager()) {
                focus_manager.set_focus(Some(&content));
            }
        }
    }

    /// `getDefaultKeybindings()`.
    #[must_use]
    pub fn get_default_keybindings() -> Bindings {
        bindings(&[
            ("tab_next", &[key::TAB]),
            ("tab_previous", &["shift+tab"]),
            ("select_up", &[key::UP]),
            ("select_down", &[key::DOWN]),
            ("cursor_left", &[key::LEFT]),
            ("cursor_right", &[key::RIGHT]),
            ("select_confirm", &[key::ENTER]),
        ])
    }

    /// `getKeybindingLabels()`.
    #[must_use]
    pub fn get_keybinding_labels(&self) -> KeybindingLabels {
        self.keybindings.get_keybinding_labels().unwrap_or_default()
    }

    /// The next or previous tab, around the ends.
    fn switch_tab(&self, forward: bool) {
        let count = self.tabs.borrow().len();
        let active_index = self.active_index.get();
        let index = if forward {
            (active_index + 1) % count
        } else {
            (active_index + count - 1) % count
        };
        self.set_active_tab(int(index));
    }

    fn active_tab(&self) -> Option<TabItem> {
        self.tabs.borrow().get(self.active_index.get()).cloned()
    }

    fn focus_manager(&self) -> Option<Rc<FocusManager>> {
        self.base
            .get_context()
            .map(|context| context.get_focus_manager())
    }

    /// Attach the content of the tab that became active.
    fn activate(&self, content: &WidgetRef) {
        self.base.attach_child(content);
        self.active_focusable_content
            .replace(find_first_focusable(content));
    }

    fn dispatch_tab_change(&self, previous_index: usize, previous_tab: &TabItem) {
        if let (Some(this), Some(active_tab)) = (self.base.this(), self.active_tab()) {
            self.base.dispatch(&mut TabChangeEvent::new(
                this,
                int(previous_index),
                int(self.active_index.get()),
                previous_tab.get_id().to_owned(),
                active_tab.get_id().to_owned(),
            ));
        }
    }

    fn refocus_after_switch(&self, focus_manager: &FocusManager) {
        let content = self.active_focusable_content.borrow().clone();
        let target = content
            .filter(|_| self.focus_content_on_switch.get())
            .or_else(|| self.base.this());
        focus_manager.set_focus(target.as_ref());
    }

    fn is_horizontal(&self) -> bool {
        matches!(self.position.get(), TabPosition::Top | TabPosition::Bottom)
    }

    fn separator(&self, text: &str) -> Vec<u8> {
        let this: &dyn Widget = self;
        this.apply_element("separator", text.as_bytes())
    }

    /// The styled label of a tab, `columns` columns wide.
    fn label(&self, label: &[u8], active: bool, columns: i64) -> Vec<u8> {
        let this: &dyn Widget = self;
        let styled = this.apply_element(if active { "tab-active" } else { "tab" }, label);

        fit(&styled, columns)
    }

    fn render_horizontal(&self, context: &RenderContext) -> Result<Lines> {
        let columns = context.get_columns();
        let at_bottom = self.position.get() == TabPosition::Bottom;
        let active_index = self.active_index.get();
        let segments: Vec<Segment> = self
            .tabs
            .borrow()
            .iter()
            .enumerate()
            .map(|(i, tab)| self.build_horizontal_tab_segment(tab, i == active_index, at_bottom))
            .collect();

        // The tabs around the active one that fit
        let mut start = active_index;
        let mut end = active_index;
        let mut used = width(&segments[active_index].middle);

        while start > 0 {
            let candidate_width = width(&segments[start - 1].middle);
            if used + candidate_width > columns {
                break;
            }
            start -= 1;
            used += candidate_width;
        }

        while let Some(candidate) = segments.get(end + 1) {
            let candidate_width = width(&candidate.middle);
            if used + candidate_width > columns {
                break;
            }
            end += 1;
            used += candidate_width;
        }

        let join = |row: fn(&Segment) -> &Vec<u8>| {
            let line: Vec<u8> = segments[start..=end]
                .iter()
                .flat_map(|segment| row(segment).iter().copied())
                .collect();
            AnsiUtils::truncate_to_width(&line, columns, b"", false)
        };
        let mut top = join(|segment| &segment.top);
        let middle = pad_line(join(|segment| &segment.middle), columns);
        let mut bottom = join(|segment| &segment.bottom);

        if at_bottom {
            top = self.pad_line_with_fill(top, columns, false);
            bottom = pad_line(bottom, columns);
        } else {
            top = pad_line(top, columns);
            bottom = self.pad_line_with_fill(bottom, columns, false);
        }

        let content_rows = (context.get_rows() - 3).max(0);
        let content_lines = if content_rows > 0 {
            self.render_active_content(&context.with_rows(content_rows))?
        } else {
            Vec::new()
        };
        let content_lines = content_lines
            .iter()
            .take(usize::try_from(content_rows).unwrap_or(0))
            .map(|line| fit(line, columns));
        let header_lines = [top, middle, bottom];

        Ok(if at_bottom {
            content_lines.chain(header_lines).collect()
        } else {
            header_lines.into_iter().chain(content_lines).collect()
        })
    }

    fn render_vertical(&self, context: &RenderContext) -> Result<Lines> {
        let columns = context.get_columns();
        let rows = context.get_rows();
        let header_at_right = self.position.get() == TabPosition::Right;
        let chars = vertical_chars(header_at_right);
        let header_width = self.compute_vertical_header_width(columns);
        let content_columns = (columns - header_width).max(0);
        let tabs = self.get_tabs();
        let tab_count = int(tabs.len());
        let active_index = self.get_active_tab_index();

        let visible_tab_count = tab_count.min((rows / HEADER_ROWS).max(1));
        let start_tab = (active_index - visible_tab_count + 1)
            .min(tab_count - visible_tab_count)
            .max(0);
        let visible_header_count = if rows < HEADER_ROWS {
            rows
        } else {
            HEADER_ROWS * visible_tab_count
        };

        // The character of each visible header row at its inner edge: a
        // continuous │ line runs beside the content, broken only at the
        // active label row, and the borders of the tab boxes connect to it
        // with junction characters.
        let first_row = HEADER_ROWS * start_tab;
        let last_row = first_row + visible_header_count - 1;
        let inner_chars = compute_vertical_inner_chars(
            &chars,
            HEADER_ROWS * active_index + 1,
            first_row,
            last_row,
        );

        // Each tab is a 3-row box: top border, label, bottom border.
        let mut header_lines = Vec::new();
        for (row, inner_char) in (first_row..).zip(inner_chars) {
            let tab_index = row / HEADER_ROWS;
            header_lines.push(match row % HEADER_ROWS {
                0 => self.build_vertical_header_border_line(
                    header_width,
                    chars.outer_top,
                    inner_char,
                    header_at_right,
                ),
                1 => {
                    let label = usize::try_from(tab_index)
                        .ok()
                        .and_then(|i| tabs.get(i))
                        .map_or("", TabItem::get_label);
                    self.build_vertical_header_label_line(
                        label,
                        tab_index == active_index,
                        header_width,
                        header_at_right,
                    )
                }
                _ => self.build_vertical_header_border_line(
                    header_width,
                    chars.outer_bottom,
                    inner_char,
                    header_at_right,
                ),
            });
        }
        let header_count = int(header_lines.len());
        let Some(last_header_line) = header_lines.pop() else {
            return Ok(Vec::new());
        };
        let first_header_line = header_lines
            .first()
            .cloned()
            .unwrap_or_else(|| last_header_line.clone());

        // Reserve 2 rows for first/last full-width separators
        let inner_rows = (rows - 2).max(0);
        let content_lines = if content_columns > 0 && inner_rows > 0 {
            self.render_active_content(&context.with_size(content_columns, inner_rows))?
        } else {
            Vec::new()
        };

        let first_line = self.pad_line_with_fill(first_header_line, columns, header_at_right);
        let last_line = self.pad_line_with_fill(last_header_line, columns, header_at_right);

        let inner_count = inner_rows
            .min((header_count - 2).max(int(content_lines.len())))
            .max(0);

        let mut lines = vec![first_line];
        for i in 0..usize::try_from(inner_count).unwrap_or(0) {
            let header = header_lines
                .get(i + 1)
                .cloned()
                .unwrap_or_else(|| spaces(header_width));
            let cells = fit(
                content_lines.get(i).map_or(&[][..], Vec::as_slice),
                content_columns,
            );
            lines.push(if header_at_right {
                [cells, header].concat()
            } else {
                [header, cells].concat()
            });
        }

        if int(lines.len()) < rows {
            lines.push(last_line);
        }

        Ok(lines)
    }

    fn render_active_content(&self, context: &RenderContext) -> Result<Lines> {
        match (self.active_tab(), self.base.get_context()) {
            (Some(tab), Some(widget_context)) => {
                widget_context.render_widget(&tab.get_content(), context)
            }
            _ => Ok(Vec::new()),
        }
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "private: the tab's state and the headers' side"
    )]
    fn build_horizontal_tab_segment(
        &self,
        tab: &TabItem,
        active: bool,
        at_bottom: bool,
    ) -> Segment {
        let chars = horizontal_chars(at_bottom);
        let label = padded_label(tab.get_label());
        let content_width = width(&label).max(1);
        let content_size = usize::try_from(content_width).unwrap_or(0);
        let border = |left: &str, fill: &str, right: &str| {
            [
                self.separator(left),
                self.separator(&fill.repeat(content_size)),
                self.separator(right),
            ]
            .concat()
        };

        let outer = border(chars.outer_left, "─", chars.outer_right);
        let middle = [
            self.separator("│"),
            self.label(&label, active, content_width),
            self.separator("│"),
        ]
        .concat();
        let inner = if active {
            border(chars.inner_left, " ", chars.inner_right)
        } else {
            border(chars.junction, "─", chars.junction)
        };

        let (top, bottom) = if at_bottom {
            (inner, outer)
        } else {
            (outer, inner)
        };

        Segment {
            top,
            middle,
            bottom,
        }
    }

    fn build_vertical_header_border_line(
        &self,
        width: i64,
        outer_char: &str,
        inner_char: &str,
        at_right: bool,
    ) -> Vec<u8> {
        if width <= 0 {
            return Vec::new();
        }

        if width == 1 {
            return self.separator(outer_char);
        }

        let (left_char, right_char) = if at_right {
            (inner_char, outer_char)
        } else {
            (outer_char, inner_char)
        };

        [
            self.separator(left_char),
            self.separator(&"─".repeat(usize::try_from(width - 2).unwrap_or(0))),
            self.separator(right_char),
        ]
        .concat()
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "private: the tab's state and the headers' side"
    )]
    fn build_vertical_header_label_line(
        &self,
        label: &str,
        active: bool,
        width: i64,
        at_right: bool,
    ) -> Vec<u8> {
        if width <= 0 {
            return Vec::new();
        }

        let outer = self.separator("│");
        if width == 1 {
            return outer;
        }

        let inner = if active {
            b" ".to_vec()
        } else {
            self.separator("│")
        };
        let inner_width = width - 2;
        let label = if inner_width == 0 {
            Vec::new()
        } else {
            self.label(&padded_label(label), active, inner_width)
        };

        if at_right {
            [inner, label, outer].concat()
        } else {
            [outer, label, inner].concat()
        }
    }

    fn compute_vertical_header_width(&self, columns: i64) -> i64 {
        let max_inner = self
            .tabs
            .borrow()
            .iter()
            .map(|tab| width(&padded_label(tab.get_label())))
            .fold(1, i64::max);

        // (int) floor($columns * 0.4)
        let share = columns.saturating_mul(2) / 5;
        let max_allowed = columns.min(share.max(3)).max(1);

        (max_inner + 2).min(max_allowed)
    }

    /// `padLineWithFill()` and `padLineWithLeftFill()`: the line continued
    /// with the separator up to the width.
    fn pad_line_with_fill(&self, line: Vec<u8>, columns: i64, at_left: bool) -> Vec<u8> {
        let fill_count = usize::try_from(columns - width(&line)).unwrap_or(0);
        if fill_count == 0 {
            return line;
        }

        let fill = self.separator(&"─".repeat(fill_count));
        if at_left {
            [fill, line].concat()
        } else {
            [line, fill].concat()
        }
    }
}

forward_focusable!(TabsWidget);

impl Widget for TabsWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        if context.get_columns() <= 0 || context.get_rows() <= 0 || self.tabs.borrow().is_empty() {
            return Ok(Vec::new());
        }

        if self.is_horizontal() {
            self.render_horizontal(context)
        } else {
            self.render_vertical(context)
        }
    }

    fn on_attach(&self, _context: &Rc<WidgetContext>) {
        if let Some(active_tab) = self.active_tab() {
            self.active_focusable_content
                .replace(find_first_focusable(&active_tab.get_content()));
        }
    }

    fn on_detach(&self) {
        self.active_focusable_content.replace(None);
    }

    fn as_parent(&self) -> Option<&dyn ParentInterface> {
        Some(self)
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }
}

impl ParentInterface for TabsWidget {
    fn all(&self) -> Vec<WidgetRef> {
        Self::all(self)
    }
}

impl WidgetContainerInterface for TabsWidget {
    fn add(&self, widget: WidgetRef) {
        Self::add(self, widget);
    }

    fn remove(&self, widget: &WidgetRef) {
        Self::remove(self, widget);
    }

    fn clear(&self) {
        Self::clear(self);
    }
}

/// The inner-edge character of each visible header row, from the first one
/// on.
fn compute_vertical_inner_chars(
    chars: &VerticalChars,
    active_label_row: i64,
    first_row: i64,
    last_row: i64,
) -> Vec<&'static str> {
    (first_row..=last_row)
        .map(|row| {
            if row == active_label_row {
                return " ";
            }

            if row % HEADER_ROWS == 1 {
                // Inactive label row
                return "│";
            }

            // Border row: determine vertical line connections
            let connect_up = row > first_row && row - 1 != active_label_row;
            let connect_down = row < last_row && row + 1 != active_label_row;

            if row == first_row || row == last_row {
                // First/last visible row: also connects to the ─ fill
                if connect_down {
                    "┬"
                } else if connect_up {
                    "┴"
                } else {
                    // Active tab at edge: no vertical connection, the line
                    // just continues
                    "─"
                }
            } else if connect_up && connect_down {
                chars.inner_cross
            } else if connect_up {
                // Inner border row: the rows around the active label row can
                // never both miss, so one of the junctions always applies
                chars.inner_up
            } else {
                chars.inner_down
            }
        })
        .collect()
}

fn find_first_focusable(widget: &WidgetRef) -> Option<WidgetRef> {
    if widget.as_focusable().is_some() {
        return Some(Rc::clone(widget));
    }

    widget
        .as_parent()?
        .all()
        .iter()
        .find_map(find_first_focusable)
}

fn is_widget_contained_in(needle: Option<&WidgetRef>, haystack: &WidgetRef) -> bool {
    let Some(needle) = needle else {
        return false;
    };

    same_widget(needle, haystack)
        || haystack.as_parent().is_some_and(|parent| {
            parent
                .all()
                .iter()
                .any(|child| is_widget_contained_in(Some(needle), child))
        })
}

/// A label on one line, a space on each side.
fn padded_label(label: &str) -> Vec<u8> {
    [b" ", to_single_line(label.as_bytes()).as_slice(), b" "].concat()
}

/// The visible width of bytes, as an int.
fn width(bytes: &[u8]) -> i64 {
    int(AnsiUtils::visible_width(bytes))
}

/// A length or index, as an int.
fn int(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// `str_repeat(' ', max(0, $count))`.
fn spaces(count: i64) -> Vec<u8> {
    vec![b' '; usize::try_from(count).unwrap_or(0)]
}

/// `padLine()`.
fn pad_line(line: Vec<u8>, columns: i64) -> Vec<u8> {
    let missing = columns - width(&line);
    [line, spaces(missing)].concat()
}

/// The line cut or padded to the columns.
fn fit(line: &[u8], columns: i64) -> Vec<u8> {
    pad_line(
        AnsiUtils::truncate_to_width(line, columns, b"", false),
        columns,
    )
}
