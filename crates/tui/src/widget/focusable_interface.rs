//! `Symfony\Component\Tui\Widget\FocusableInterface`: a widget that can
//! receive focus and keyboard input.
//!
//! Upstream: symfony/tui Widget/FocusableInterface.php
#![expect(
    clippy::disallowed_types,
    reason = "the input callback is shared with the input handling that calls it, as a PHP closure"
)]

use std::rc::Rc;

use super::keybindings_trait::KeybindingLabels;
use crate::input::Keybindings;

/// An input callback: `callable(string): bool`, which returns whether it
/// handled the input.
pub type InputCallback = Rc<dyn Fn(&[u8]) -> bool>;

/// `FocusableInterface`.
pub trait FocusableInterface {
    /// `isFocused()`.
    fn is_focused(&self) -> bool;

    /// `setFocused()`.
    fn set_focused(&self, focused: bool);

    /// Set a callback that sees the input before the widget does; when it
    /// returns true, the widget does not handle the input.
    fn on_input(&self, callback: Option<InputCallback>);

    /// Handle keyboard input.
    fn handle_input(&self, data: &[u8]);

    /// The keybindings: the widget's defaults, then the application's,
    /// then the widget's own.
    fn get_keybindings(&self) -> Keybindings;

    /// `setKeybindings()`.
    fn set_keybindings(&self, keybindings: Option<Rc<Keybindings>>);

    /// The ordered display labels of the keybindings shown in a
    /// `KeyBindingWidget`: which actions are displayed, in what order and
    /// with what labels. Empty means all of them, with humanized action
    /// names.
    fn get_keybinding_labels(&self) -> KeybindingLabels;

    /// Set explicit display labels, before the widget's defaults; `None`
    /// reverts to those.
    fn set_keybinding_labels(&self, labels: Option<KeybindingLabels>);
}

/// `use FocusableTrait; use KeybindingsTrait;` for a widget with the fields
/// `base`, `focusable` and `keybindings`: the traits' methods and the
/// widget as a [`FocusableInterface`]. The widget has its own
/// `handle_input()`, `get_default_keybindings()` and
/// `get_keybinding_labels()`.
macro_rules! forward_focusable {
    ($widget:ty) => {
        impl $widget {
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
            pub fn get_keybindings(&self) -> $crate::input::Keybindings {
                self.keybindings
                    .get_keybindings(&self.base, Self::get_default_keybindings())
            }

            /// `setKeybindings()`.
            pub fn set_keybindings(
                &self,
                keybindings: Option<Rc<$crate::input::Keybindings>>,
            ) -> &Self {
                self.keybindings.set_keybindings(&self.base, keybindings);
                self
            }

            /// `setKeybindingLabels()`.
            pub fn set_keybinding_labels(
                &self,
                labels: Option<$crate::widget::KeybindingLabels>,
            ) -> &Self {
                self.keybindings.set_keybinding_labels(&self.base, labels);
                self
            }

            /// `onInput()`.
            pub fn on_input(&self, callback: Option<$crate::widget::InputCallback>) -> &Self {
                self.keybindings.on_input(callback);
                self
            }
        }

        impl $crate::widget::FocusableInterface for $widget {
            fn is_focused(&self) -> bool {
                Self::is_focused(self)
            }

            fn set_focused(&self, focused: bool) {
                Self::set_focused(self, focused);
            }

            fn on_input(&self, callback: Option<$crate::widget::InputCallback>) {
                Self::on_input(self, callback);
            }

            fn handle_input(&self, data: &[u8]) {
                Self::handle_input(self, data);
            }

            fn get_keybindings(&self) -> $crate::input::Keybindings {
                Self::get_keybindings(self)
            }

            fn set_keybindings(&self, keybindings: Option<Rc<$crate::input::Keybindings>>) {
                Self::set_keybindings(self, keybindings);
            }

            fn get_keybinding_labels(&self) -> $crate::widget::KeybindingLabels {
                Self::get_keybinding_labels(self)
            }

            fn set_keybinding_labels(&self, labels: Option<$crate::widget::KeybindingLabels>) {
                Self::set_keybinding_labels(self, labels);
            }
        }
    };
}

pub(super) use forward_focusable;
