//! `Symfony\Component\Tui\Widget\FocusableTrait`: the focus state of a
//! focusable widget.
//!
//! Upstream: symfony/tui Widget/FocusableTrait.php

use std::cell::Cell;

use super::AbstractWidget;

/// `FocusableTrait`: a focusable widget holds one and forwards
/// `isFocused()` and `setFocused()` to it.
#[derive(Debug, Default)]
pub struct FocusableTrait {
    focused: Cell<bool>,
}

impl FocusableTrait {
    /// `isFocused()`.
    #[must_use]
    pub fn is_focused(&self) -> bool {
        self.focused.get()
    }

    /// `setFocused()`: a change invalidates the widget.
    pub fn set_focused(&self, base: &AbstractWidget, focused: bool) {
        if self.focused.get() != focused {
            self.focused.set(focused);
            base.invalidate();
        }
    }
}
