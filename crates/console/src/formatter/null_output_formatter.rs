//! Port of Symfony\Component\Console\Formatter\NullOutputFormatter.php: a
//! formatter that formats nothing.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Formatter/NullOutputFormatter.php

use super::null_output_formatter_style::NullOutputFormatterStyle;
use super::output_formatter_style::OutputFormatterStyle;

/// `NullOutputFormatter`.
#[derive(Debug, Default)]
pub struct NullOutputFormatter {
    /// `$style`, made at the first `getStyle()`.
    style: Option<NullOutputFormatterStyle>,
}

#[expect(
    clippy::unused_self,
    reason = "the methods of OutputFormatterInterface, which this formatter ignores"
)]
impl NullOutputFormatter {
    /// `new NullOutputFormatter()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `format($message)`: null.
    pub const fn format(&self, _message: Option<&str>) -> Option<String> {
        None
    }

    /// `getStyle($name)`: one null style, whatever the name.
    pub fn get_style(&mut self, _name: &str) -> &mut NullOutputFormatterStyle {
        // to comply with the interface we must return a OutputFormatterStyleInterface
        self.style.get_or_insert_with(NullOutputFormatterStyle::new)
    }

    /// The style `getStyle()` made, if it was called.
    pub const fn style(&self) -> Option<&NullOutputFormatterStyle> {
        self.style.as_ref()
    }

    /// `hasStyle($name)`: false.
    pub const fn has_style(&self, _name: &str) -> bool {
        false
    }

    /// `isDecorated()`: false.
    pub const fn is_decorated(&self) -> bool {
        false
    }

    /// `setDecorated($decorated)`: does nothing.
    pub const fn set_decorated(&mut self, _decorated: bool) {
        // do nothing
    }

    /// `setStyle($name, $style)`: does nothing.
    pub fn set_style(&mut self, _name: &str, _style: OutputFormatterStyle) {
        // do nothing
    }
}
