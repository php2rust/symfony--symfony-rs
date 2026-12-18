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

use super::{AbstractWidget, InputCallback};
use crate::input::{Bindings, Keybindings};

/// `KeybindingsTrait`: a focusable widget holds one and forwards
/// `getKeybindings()`, `setKeybindings()` and `onInput()` to it.
#[derive(Default)]
pub struct KeybindingsTrait {
    keybindings: RefCell<Option<Rc<Keybindings>>>,
    on_input: RefCell<Option<InputCallback>>,
}

impl KeybindingsTrait {
    /// `getKeybindings()`: the widget's `getDefaultKeybindings()`, then
    /// the application's keybindings, then the widget's own, later ones
    /// replacing an action's keys, with the application's key parser.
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

        Keybindings::new(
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
