//! `Symfony\Component\Tui\Widget\SettingsListWidget`: a settings panel
//! with value cycling and submenus.
//!
//! Upstream: symfony/tui Widget/SettingsListWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget and its items are shared by its parent, the focus manager and the submenu callbacks, as PHP objects"
)]

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::setting_item::SubmenuDone;
use super::{
    AbstractWidget, FocusableInterface, FocusableTrait, InputCallback, KeybindingLabels,
    KeybindingsTrait, Lines, ParentInterface, SettingItem, Widget, WidgetRef, downcast,
    same_widget,
};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::ansi::text_wrapper::TextWrapper;
use crate::event::{CancelEvent, EventClass, Listener, SelectEvent, SettingChangeEvent};
use crate::input::{Bindings, Keybindings, key};
use crate::render::RenderContext;

/// `SettingsListWidget`.
pub struct SettingsListWidget {
    base: AbstractWidget,
    focusable: FocusableTrait,
    keybindings: KeybindingsTrait,
    items: Vec<Rc<SettingItem>>,
    max_visible: i64,
    selected_index: Cell<usize>,
    /// Submenu state.
    active_submenu: RefCell<Option<WidgetRef>>,
    /// `$submenuListeners`: the listeners added to the application's
    /// dispatcher for the open submenu, with their event class.
    submenu_listeners: RefCell<Vec<(&'static str, Listener)>>,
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

impl SettingsListWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\SettingsListWidget";

    /// `new SettingsListWidget($items)`: 10 items visible.
    #[must_use]
    pub fn new(items: Vec<SettingItem>) -> Rc<Self> {
        Self::with(items, 10, None)
    }

    /// `new SettingsListWidget($items, $maxVisible, $keybindings)`.
    #[must_use]
    pub fn with(
        items: Vec<SettingItem>,
        max_visible: i64,
        keybindings: Option<Rc<Keybindings>>,
    ) -> Rc<Self> {
        let widget = Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            focusable: FocusableTrait::default(),
            keybindings: KeybindingsTrait::default(),
            items: items.into_iter().map(Rc::new).collect(),
            max_visible,
            selected_index: Cell::new(0),
            active_submenu: RefCell::new(None),
            submenu_listeners: RefCell::new(Vec::new()),
        };
        if keybindings.is_some() {
            widget
                .keybindings
                .set_keybindings(&widget.base, keybindings);
        }

        AbstractWidget::share(widget)
    }

    /// `updateValue()`: the value of a setting.
    pub fn update_value(&self, id: &str, value: &[u8]) {
        if let Some(item) = self.items.iter().find(|item| item.get_id() == id)
            && item.get_current_value() != value
        {
            item.set_current_value(value);
            self.base.invalidate();
        }
    }

    /// `getValue()`: the current value of a setting.
    #[must_use]
    pub fn get_value(&self, id: &str) -> Option<Vec<u8>> {
        self.items
            .iter()
            .find(|item| item.get_id() == id)
            .map(|item| item.get_current_value())
    }

    /// `onChange()`.
    pub fn on_change(&self, callback: impl Fn(&mut SettingChangeEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `onCancel()`.
    pub fn on_cancel(&self, callback: impl Fn(&mut CancelEvent) + 'static) -> &Self {
        self.base.on(callback);
        self
    }

    /// `all()`: the open submenu, if any.
    #[must_use]
    pub fn all(&self) -> Vec<WidgetRef> {
        self.active_submenu.borrow().iter().cloned().collect()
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

    /// `handleInput()`.
    pub fn handle_input(&self, data: &[u8]) {
        if self.keybindings.input_handled(data) {
            return;
        }

        // If submenu is active, forward input to it
        let active_submenu = self.active_submenu.borrow().clone();
        if let Some(submenu) = active_submenu {
            if let Some(focusable) = submenu.as_focusable() {
                focusable.handle_input(data);
            }
            self.base.invalidate();

            return;
        }

        if self.items.is_empty() {
            return;
        }

        let kb = self.get_keybindings();
        let selected_index = int(self.selected_index.get());
        let last = int(self.items.len()) - 1;

        // Navigation
        let next_index = if kb.matches(data, "select_up") {
            Some((selected_index - 1).max(0))
        } else if kb.matches(data, "select_down") {
            Some(last.min(selected_index + 1))
        } else if kb.matches(data, "select_page_up") {
            Some((selected_index - self.max_visible).max(0))
        } else if kb.matches(data, "select_page_down") {
            Some(last.min(selected_index.saturating_add(self.max_visible)))
        } else {
            None
        };
        if let Some(next_index) = next_index {
            if selected_index != next_index {
                self.selected_index.set(index(next_index));
                self.base.invalidate();
            }

            return;
        }

        // Activate (cycle value or open submenu)
        if kb.matches(data, "select_confirm") || data == b" " {
            self.activate_current_item();

            return;
        }

        // Cycle value forward (Right arrow)
        if kb.matches(data, "cursor_right") {
            self.cycle_value(1);

            return;
        }

        // Cycle value backward (Left arrow)
        if kb.matches(data, "cursor_left") {
            self.cycle_value(-1);

            return;
        }

        // Cancel
        if kb.matches(data, "select_cancel")
            && let Some(this) = self.base.this()
        {
            self.base.dispatch(&mut CancelEvent::new(this));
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

    /// `dispatch(new SettingChangeEvent($this, $id, $value))`.
    fn dispatch_change(&self, item: &SettingItem, value: &[u8]) {
        if let Some(this) = self.base.this() {
            self.base
                .dispatch(&mut SettingChangeEvent::new(this, item.get_id(), value));
        }
    }

    /// `cycleValue()`: the current item's value, forward or backward.
    fn cycle_value(&self, direction: i64) {
        let Some(item) = self.items.get(self.selected_index.get()) else {
            return;
        };

        // Only cycle if item has predefined values
        if !item.has_values() {
            return;
        }

        let values = item.get_values();
        let value_count = int(values.len());
        let current_value = item.get_current_value();
        let current_index = values.iter().position(|value| *value == current_value);

        let next_index = match current_index {
            // The value is not one of the offered ones, so there is no
            // position to step from: step onto the list instead. Reading the
            // miss as index 0 sent both directions to the same value and
            // disagreed with what activating the item does.
            None => {
                if direction > 0 {
                    0
                } else {
                    value_count - 1
                }
            }
            // Calculate next index with wrapping
            Some(current_index) => (int(current_index) + direction + value_count) % value_count,
        };

        let new_value = values[index(next_index)].clone();

        item.set_current_value(&new_value);
        self.base.invalidate();
        self.dispatch_change(item, &new_value);
    }

    /// `renderItem()`.
    fn render_item(&self, item: &SettingItem, is_selected: bool, columns: i64) -> Vec<u8> {
        let cursor: &[u8] = if is_selected {
            "→ ".as_bytes()
        } else {
            b"  "
        };
        // A line break would add a row that the widget does not count
        let label = to_single_line(item.get_label());
        let value = to_single_line(&item.get_current_value());
        let label = if is_selected {
            self.this().apply_element("label-selected", &label)
        } else {
            label
        };
        let value = self.this().apply_element(
            if is_selected {
                "value-selected"
            } else {
                "value"
            },
            &value,
        );

        // Calculate spacing
        let label_width = width(&[cursor, &label].concat());
        let value_width = width(&value);
        let spacing = (columns - label_width - value_width - 2).max(1);

        let line = [cursor, &label, &vec![b' '; index(spacing)], &value].concat();

        AnsiUtils::truncate_to_width(&line, columns, b"...", false)
    }

    /// `getHint()`.
    fn get_hint(&self) -> Vec<u8> {
        let kb = self.get_keybindings();
        let name = |action: &str| -> Option<Vec<u8>> {
            let key = kb.get_bindings(action).first()?;
            Some(match key.as_str() {
                "up" => "↑".as_bytes().to_vec(),
                "down" => "↓".as_bytes().to_vec(),
                "escape" | "esc" => b"Esc".to_vec(),
                _ => ucwords(&key.replace('_', " ")),
            })
        };

        let up = name("select_up");
        let down = name("select_down");

        let navigate = if up.as_deref() == Some("↑".as_bytes())
            && down.as_deref() == Some("↓".as_bytes())
        {
            vec![Some("↑↓".as_bytes().to_vec())]
        } else {
            vec![up, down]
        };

        let mut hint = Vec::new();
        for (action, keys) in [
            ("Navigate", navigate),
            // Space always activates, see handleInput()
            (
                "Activate",
                vec![name("select_confirm"), Some(b"Space".to_vec())],
            ),
            ("Cancel", vec![name("select_cancel")]),
        ] {
            let mut unique: Vec<Vec<u8>> = Vec::new();
            for key in keys.into_iter().flatten() {
                if !unique.contains(&key) {
                    unique.push(key);
                }
            }
            if !unique.is_empty() {
                hint.extend_from_slice(b"  ");
                hint.extend(unique.join(&b'/'));
                hint.push(b' ');
                hint.extend_from_slice(action.as_bytes());
            }
        }

        hint
    }

    /// `activateCurrentItem()`: cycle the value or open the submenu.
    fn activate_current_item(&self) {
        let Some(item) = self.items.get(self.selected_index.get()) else {
            return;
        };

        // If item has predefined values, cycle through them
        if item.has_values() {
            let values = item.get_values();
            let current_value = item.get_current_value();
            let current_index = values.iter().position(|value| *value == current_value);
            let next_index =
                current_index.map_or(0, |current_index| current_index + 1) % values.len();
            let new_value = values[next_index].clone();

            item.set_current_value(&new_value);
            self.base.invalidate();
            self.dispatch_change(item, &new_value);

            return;
        }

        // If item has a submenu, open it
        let Ok(factory) = item.get_submenu() else {
            return;
        };

        let this: Weak<dyn Widget> = self.base.this().map_or_else(
            || Weak::<Self>::new() as Weak<dyn Widget>,
            |this| Rc::downgrade(&this),
        );
        let done_item = Rc::clone(item);
        let on_done: SubmenuDone = Rc::new(move |selected_value: Option<&[u8]>| {
            let Some(widget) = this.upgrade() else {
                return;
            };
            let Some(list) = downcast::<Self>(&widget) else {
                return;
            };
            list.close_submenu(&done_item, selected_value);
        });

        let submenu = factory(&item.get_current_value(), Rc::clone(&on_done));
        self.active_submenu.replace(Some(Rc::clone(&submenu)));

        if let Some(context) = self.base.get_context()
            && let Some(this) = self.base.this()
        {
            context.attach_child(&this, &submenu);

            // Wire submenu events: when the inner widget dispatches
            // SelectEvent or CancelEvent, route to the onDone callback
            let dispatcher = context.get_event_dispatcher();
            let select_listener = {
                let (target, on_done) = (Rc::downgrade(&submenu), Rc::clone(&on_done));
                dispatcher.listen(
                    move |e: &mut SelectEvent| {
                        if is_target(e.get_target(), &target) {
                            on_done(Some(e.get_value()));
                        }
                    },
                    0,
                )
            };
            let cancel_listener = {
                let target = Rc::downgrade(&submenu);
                dispatcher.listen(
                    move |e: &mut CancelEvent| {
                        if is_target(e.get_target(), &target) {
                            on_done(None);
                        }
                    },
                    0,
                )
            };
            self.submenu_listeners.replace(vec![
                (SelectEvent::CLASS, select_listener),
                (CancelEvent::CLASS, cancel_listener),
            ]);
        }
        self.base.invalidate();
    }

    /// The `$onDone` closure of a submenu: close it, and take its value.
    fn close_submenu(&self, item: &SettingItem, selected_value: Option<&[u8]>) {
        self.remove_submenu_listeners();

        let active_submenu = self.active_submenu.take();
        if let Some(submenu) = active_submenu
            && let Some(context) = self.base.get_context()
        {
            context.detach_child(&submenu);
        }

        if let Some(selected_value) = selected_value {
            item.set_current_value(selected_value);
            self.base.invalidate();
            self.dispatch_change(item, selected_value);
        } else {
            self.base.invalidate();
        }
    }

    /// `removeSubmenuListeners()`.
    fn remove_submenu_listeners(&self) {
        let submenu_listeners = self.submenu_listeners.take();
        if submenu_listeners.is_empty() {
            return;
        }

        if let Some(context) = self.base.get_context() {
            let dispatcher = context.get_event_dispatcher();
            for (event_class, listener) in &submenu_listeners {
                dispatcher.remove_listener(event_class, listener);
            }
        }
    }
}

impl Widget for SettingsListWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        let columns = context.get_columns();

        // If submenu is active, render it through the Renderer pipeline
        // so its style (padding, border, background) is properly applied
        let active_submenu = self.active_submenu.borrow().clone();
        if let Some(submenu) = active_submenu
            && let Some(widget_context) = self.base.get_context()
        {
            return widget_context.render_widget(&submenu, context);
        }

        let mut lines = Vec::new();
        let count = int(self.items.len());
        let selected_index = int(self.selected_index.get());

        // Calculate visible range
        let start_index = (selected_index - self.max_visible.div_euclid(2))
            .min(count - self.max_visible)
            .max(0);
        let end_index = (start_index + self.max_visible).min(count);

        // Render items
        for i in start_index..end_index {
            let item = &self.items[index(i)];
            let is_selected = i == selected_index;

            lines.push(self.render_item(item, is_selected, columns));

            // Add description for selected item
            if is_selected
                && let Some(description) = item.get_description()
                && columns > 2
            {
                for desc_line in TextWrapper::wrap_text_with_ansi(description, columns - 2) {
                    lines.push(
                        [
                            b"  ".to_vec(),
                            self.this().apply_element("description", &desc_line),
                        ]
                        .concat(),
                    );
                }
            }
        }

        // Add hint
        let hint = self.this().apply_element("hint", &self.get_hint());
        lines.push(AnsiUtils::truncate_to_width(&hint, columns, b"...", false));

        Ok(lines)
    }

    fn on_detach(&self) {
        self.remove_submenu_listeners();
        self.active_submenu.replace(None);
    }

    fn as_parent(&self) -> Option<&dyn ParentInterface> {
        Some(self)
    }

    fn as_focusable(&self) -> Option<&dyn FocusableInterface> {
        Some(self)
    }
}

impl ParentInterface for SettingsListWidget {
    fn all(&self) -> Vec<WidgetRef> {
        Self::all(self)
    }
}

impl FocusableInterface for SettingsListWidget {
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

/// `$e->getTarget() === $submenu`.
fn is_target(target: &WidgetRef, submenu: &Weak<dyn Widget>) -> bool {
    submenu
        .upgrade()
        .is_some_and(|submenu| same_widget(target, &submenu))
}

/// `ucwords($text, ' +')`: the first letter and each letter after a space
/// or a `+` in upper case (ASCII, as PHP 8 does).
fn ucwords(text: &str) -> Vec<u8> {
    let mut result = Vec::with_capacity(text.len());
    let mut word_start = true;
    for &b in text.as_bytes() {
        result.push(if word_start {
            b.to_ascii_uppercase()
        } else {
            b
        });
        word_start = b == b' ' || b == b'+';
    }
    result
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
