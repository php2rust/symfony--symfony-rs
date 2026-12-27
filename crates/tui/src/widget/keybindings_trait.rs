//! `Symfony\Component\Tui\Widget\KeybindingsTrait`: the keybindings and
//! input callback of a focusable widget.
//!
//! Upstream: symfony/tui Widget/KeybindingsTrait.php
#![expect(
    clippy::disallowed_types,
    reason = "keybindings are compared by identity, as PHP objects"
)]

use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexMap;

use super::{AbstractWidget, InputCallback};
use crate::input::{Bindings, Keybindings};

/// The display labels of keybindings, in the order they are shown: action
/// name to label.
pub type KeybindingLabels = IndexMap<String, String>;

/// `$a === $b`: the same labels in the same order.
pub(super) fn same_labels(a: &KeybindingLabels, b: &KeybindingLabels) -> bool {
    a.iter().eq(b)
}

/// The `getDefaultKeybindings()` array of a widget.
pub(super) fn bindings(bindings: &[(&str, &[&str])]) -> Bindings {
    bindings
        .iter()
        .map(|&(action, keys)| {
            (
                action.to_owned(),
                keys.iter().map(|&key| key.to_owned()).collect(),
            )
        })
        .collect()
}

/// `KeybindingsTrait`: a focusable widget holds one and forwards
/// `getKeybindings()`, `setKeybindings()` and `onInput()` to it.
#[derive(Default)]
pub struct KeybindingsTrait {
    keybindings: RefCell<Option<Rc<Keybindings>>>,
    on_input: RefCell<Option<InputCallback>>,
    keybinding_labels: RefCell<Option<KeybindingLabels>>,
}

impl KeybindingsTrait {
    /// `getKeybindings()`: the widget's `getDefaultKeybindings()`, then
    /// the application's keybindings, then the widget's own, later ones
    /// replacing an action's keys, with the application's key parser.
    ///
    /// The first key of an action is the primary one, which
    /// `KeyBindingWidget` displays; the others are functional aliases (e.g.
    /// Emacs-style alternatives).
    #[must_use]
    pub fn get_keybindings(&self, base: &AbstractWidget, defaults: Bindings) -> Keybindings {
        let context = base.get_context().map(|context| context.keybindings());
        let mut bindings = defaults;
        if let Some(context) = &context {
            for (action, keys) in context.all() {
                bindings.insert(action.clone(), keys.clone());
            }
        }
        if let Some(own) = &*self.keybindings.borrow() {
            for (action, keys) in own.all() {
                bindings.insert(action.clone(), keys.clone());
            }
        }

        Keybindings::validated(
            bindings,
            context.map(|context| context.get_parser().clone()),
        )
    }

    /// `setKeybindings()`: a change invalidates the widget.
    pub fn set_keybindings(&self, base: &AbstractWidget, keybindings: Option<Rc<Keybindings>>) {
        let same = match (&*self.keybindings.borrow(), &keybindings) {
            (Some(current), Some(keybindings)) => Rc::ptr_eq(current, keybindings),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.keybindings.replace(keybindings);
            base.invalidate();
        }
    }

    /// The labels set with [`Self::set_keybinding_labels()`]; without them,
    /// `getKeybindingLabels()` gives the widget's defaults.
    #[must_use]
    pub fn get_keybinding_labels(&self) -> Option<KeybindingLabels> {
        self.keybinding_labels.borrow().clone()
    }

    /// `setKeybindingLabels()`: a change invalidates the widget.
    pub fn set_keybinding_labels(&self, base: &AbstractWidget, labels: Option<KeybindingLabels>) {
        let same = match (&*self.keybinding_labels.borrow(), &labels) {
            (Some(current), Some(labels)) => same_labels(current, labels),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.keybinding_labels.replace(labels);
            base.invalidate();
        }
    }

    /// `onInput()`.
    pub fn on_input(&self, callback: Option<InputCallback>) {
        self.on_input.replace(callback);
    }

    /// Whether the input callback handled the input:
    /// `null !== $this->onInput && ($this->onInput)($data)`.
    pub fn input_handled(&self, data: &[u8]) -> bool {
        let callback = self.on_input.borrow().clone();
        callback.is_some_and(|callback| callback(data))
    }
}
