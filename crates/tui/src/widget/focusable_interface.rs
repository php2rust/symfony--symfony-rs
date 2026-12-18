//! `Symfony\Component\Tui\Widget\FocusableInterface`: a widget that can
//! receive focus and keyboard input.
//!
//! Upstream: symfony/tui Widget/FocusableInterface.php
#![expect(
    clippy::disallowed_types,
    reason = "the input callback is shared with the input handling that calls it, as a PHP closure"
)]

use std::rc::Rc;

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
}
