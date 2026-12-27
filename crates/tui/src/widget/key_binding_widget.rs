//! `Symfony\Component\Tui\Widget\KeyBindingWidget`: displays the
//! keybindings of the currently focused widget.
//!
//! It renders a styled key badge followed by the action label per
//! keybinding, and updates when the focus changes or when the bindings or
//! labels of the focused widget change.
//!
//! Styleable sub-elements via the style sheet: `::key` and `::action` for
//! the focused widget's bindings, `::global-key` and `::global-action` for
//! the global ones.
//!
//! Upstream: symfony/tui Widget/KeyBindingWidget.php
#![expect(
    clippy::disallowed_types,
    reason = "a widget is shared by its parent and the application, as a PHP object"
)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use symfony_event_dispatcher_contracts::EventObject;

use super::keybindings_trait::{KeybindingLabels, same_labels};
use super::{AbstractWidget, Lines, Widget, WidgetContext, WidgetRef};
use crate::Result;
use crate::ansi::AnsiUtils;
use crate::event::event_dispatcher::Listener;
use crate::event::{EventClass, FocusEvent};
use crate::input::{Bindings, Keybindings, key};
use crate::php::to_single_line;
use crate::render::RenderContext;

/// A displayed binding: `array{label: string, keys: string[]}`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    label: Vec<u8>,
    keys: Vec<String>,
}

/// `KeyBindingWidget`.
pub struct KeyBindingWidget {
    base: AbstractWidget,
    current_items: RefCell<Vec<Item>>,
    global_items: RefCell<Vec<Item>>,
    key_labels: RefCell<KeybindingLabels>,
    focus_listener: RefCell<Option<Listener>>,
    gap: Cell<i64>,
    separator: RefCell<Vec<u8>>,
}

impl KeyBindingWidget {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Tui\\Widget\\KeyBindingWidget";

    /// `new KeyBindingWidget()`.
    #[must_use]
    pub fn new() -> Rc<Self> {
        AbstractWidget::share(Self {
            base: AbstractWidget::new(&[Self::CLASS]),
            current_items: RefCell::new(Vec::new()),
            global_items: RefCell::new(Vec::new()),
            key_labels: RefCell::new(KeybindingLabels::new()),
            focus_listener: RefCell::new(None),
            gap: Cell::new(2),
            separator: RefCell::new(" │ ".into()),
        })
    }

    /// `setGap()`.
    pub fn set_gap(&self, gap: i64) -> &Self {
        if self.gap.get() != gap {
            self.gap.set(gap.max(0));
            self.base.invalidate();
        }
        self
    }

    /// `setSeparator()`.
    pub fn set_separator(&self, separator: impl Into<Vec<u8>>) -> &Self {
        let separator = separator.into();
        if *self.separator.borrow() != separator {
            self.separator.replace(separator);
            self.base.invalidate();
        }
        self
    }

    /// Override the display label of individual keys (key identifier to
    /// label), e.g. to use platform-specific symbols or plain text; `None`
    /// reverts to the defaults from [`key::label()`].
    pub fn set_key_labels(&self, labels: Option<KeybindingLabels>) -> &Self {
        let labels = labels.unwrap_or_default();
        if !same_labels(&self.key_labels.borrow(), &labels) {
            self.key_labels.replace(labels);
            self.base.invalidate();
        }
        self
    }

    /// Set the global bindings, with the labels of the actions to show;
    /// without labels, all of them with humanized action names.
    pub fn set_global_keybindings(
        &self,
        bindings: &Keybindings,
        labels: Option<&KeybindingLabels>,
    ) -> &Self {
        let items = build_items(bindings.all(), labels);
        if *self.global_items.borrow() != items {
            self.global_items.replace(items);
            self.base.invalidate();
        }
        self
    }

    fn key_label(&self, key: &str) -> Vec<u8> {
        let label = self
            .key_labels
            .borrow()
            .get(key)
            .cloned()
            .unwrap_or_else(|| key::label(key));

        to_single_line(label.as_bytes())
    }

    fn update_bindings(&self, target: &WidgetRef) {
        let Some(target) = target.as_focusable() else {
            return;
        };
        let labels = target.get_keybinding_labels();
        let items = build_items(
            target.get_keybindings().all(),
            (!labels.is_empty()).then_some(&labels),
        );

        if *self.current_items.borrow() != items {
            self.current_items.replace(items);
            self.base.invalidate();
        }
    }

    /// One binding: the styled badge and label, and their width.
    fn render_item(&self, item: &Item, key_element: &str, action_element: &str) -> (Vec<u8>, i64) {
        let this: &dyn Widget = self;
        let key_label = item.keys.first().map_or_default(|key| self.key_label(key));
        let badge = [b" ", key_label.as_slice(), b" "].concat();
        let item_width = width(&badge) + 1 + width(&item.label);

        let mut content = this.apply_element(key_element, &badge);
        content.push(b' ');
        content.extend(this.apply_element(action_element, &item.label));

        (content, item_width)
    }
}

impl Widget for KeyBindingWidget {
    fn base(&self) -> &AbstractWidget {
        &self.base
    }

    fn before_render(&self) {
        if let Some(focused) = self
            .base
            .get_context()
            .and_then(|context| context.get_focus_manager().get_focus())
        {
            self.update_bindings(&focused);
        }
    }

    fn render(&self, context: &RenderContext) -> Result<Lines> {
        let columns = context.get_columns();
        let gap = self.gap.get();
        let gap_str = spaces(gap);
        let separator = self.separator.borrow().clone();

        // Right group (global), anchored to the end of the last line
        let mut right_parts = Vec::new();
        let mut right_width = 0;
        let separator_width = width(&separator);
        for item in self.global_items.borrow().iter() {
            let (part, item_width) = self.render_item(item, "global-key", "global-action");
            right_width += item_width + if right_parts.is_empty() { 0 } else { gap };
            right_parts.push(part);
        }
        let has_right = !right_parts.is_empty();
        let right = right_parts.join(gap_str.as_slice());
        if has_right {
            right_width += separator_width;
        }

        // Left group (focused widget) wraps onto multiple lines;
        // the last line must leave room for globals
        let mut lines: Vec<(Vec<u8>, i64)> = Vec::new();
        let mut line_parts: Vec<Vec<u8>> = Vec::new();
        let mut line_width = 0;

        for item in self.current_items.borrow().iter() {
            let (part, item_width) = self.render_item(item, "key", "action");
            let mut added_width = item_width + if line_parts.is_empty() { 0 } else { gap };

            if !line_parts.is_empty() && line_width + added_width > columns {
                lines.push((line_parts.join(gap_str.as_slice()), line_width));
                line_parts.clear();
                line_width = 0;
                added_width = item_width;
            }

            line_parts.push(part);
            line_width += added_width;
        }

        if !line_parts.is_empty() {
            lines.push((line_parts.join(gap_str.as_slice()), line_width));
        }

        // The last line combines the left remainder with the globals
        // (flex space between); the others are full-width left content
        let Some((last_content, last_width)) = lines.pop() else {
            if !has_right {
                return Ok(Vec::new());
            }

            right_width -= separator_width;
            let line = [spaces(columns - right_width), right].concat();

            return Ok(vec![clamp(line, right_width.max(columns), columns)]);
        };

        let mut result: Lines = lines
            .into_iter()
            .map(|(content, width)| clamp(content, width, columns))
            .collect();

        if !has_right {
            result.push(clamp(last_content, last_width, columns));
        } else if last_width + right_width <= columns {
            result.push(
                [
                    last_content,
                    spaces(columns - last_width - right_width),
                    separator,
                    right,
                ]
                .concat(),
            );
        } else {
            result.push(clamp(last_content, last_width, columns));
            result.push(clamp(
                [spaces(columns - right_width), separator, right].concat(),
                right_width.max(columns),
                columns,
            ));
        }

        Ok(result)
    }

    fn on_attach(&self, context: &Rc<WidgetContext>) {
        let this = self.base.this().as_ref().map(Rc::downgrade);
        let listener = move |event: &mut dyn EventObject| {
            let widget = this
                .as_ref()
                .and_then(std::rc::Weak::upgrade)
                .and_then(|widget| super::downcast::<Self>(&widget));
            if let (Some(widget), Some(event)) = (widget, event.downcast_mut::<FocusEvent>()) {
                widget.update_bindings(event.get_target());
            }
        };
        self.focus_listener
            .replace(Some(context.get_event_dispatcher().add_listener(
                FocusEvent::CLASS,
                listener,
                0,
            )));

        if let Some(focused) = context.get_focus_manager().get_focus() {
            self.update_bindings(&focused);
        }
    }

    fn on_detach(&self) {
        if let Some(listener) = self.focus_listener.take()
            && let Some(context) = self.base.get_context()
        {
            context
                .get_event_dispatcher()
                .remove_listener(FocusEvent::CLASS, &listener);
        }
    }
}

fn build_items(bindings: &Bindings, labels: Option<&KeybindingLabels>) -> Vec<Item> {
    match labels {
        Some(labels) => labels
            .iter()
            .filter_map(|(action, label)| {
                let keys = bindings.get(action).filter(|keys| !keys.is_empty())?;

                Some(Item {
                    label: to_single_line(label.as_bytes()),
                    keys: keys.clone(),
                })
            })
            .collect(),
        None => bindings
            .iter()
            .filter(|(_, keys)| !keys.is_empty())
            .map(|(action, keys)| Item {
                label: humanize(action),
                keys: keys.clone(),
            })
            .collect(),
    }
}

/// `ucwords(str_replace('_', ' ', $action))`.
fn humanize(action: &str) -> Vec<u8> {
    let mut label = action.replace('_', " ").into_bytes();
    let mut word_start = true;
    for byte in &mut label {
        if word_start {
            byte.make_ascii_uppercase();
        }
        word_start = matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x0b);
    }

    label
}

/// The visible width of bytes, as an int.
fn width(bytes: &[u8]) -> i64 {
    i64::try_from(AnsiUtils::visible_width(bytes)).unwrap_or(i64::MAX)
}

/// `str_repeat(' ', max(0, $count))`.
fn spaces(count: i64) -> Vec<u8> {
    vec![b' '; usize::try_from(count).unwrap_or(0)]
}

fn clamp(line: Vec<u8>, width: i64, columns: i64) -> Vec<u8> {
    if width > columns {
        AnsiUtils::truncate_to_width(&line, columns, b"...", false)
    } else {
        line
    }
}
