//! Port of Symfony\Component\Console\Formatter\NullOutputFormatterStyle.php:
//! a style that leaves the text as it is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Formatter/NullOutputFormatterStyle.php

/// `NullOutputFormatterStyle`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NullOutputFormatterStyle;

#[expect(
    clippy::unused_self,
    clippy::trivially_copy_pass_by_ref,
    reason = "the methods of OutputFormatterStyleInterface, which this style ignores"
)]
impl NullOutputFormatterStyle {
    /// `new NullOutputFormatterStyle()`.
    pub const fn new() -> Self {
        Self
    }

    /// `apply($text)`: the text.
    pub fn apply(&self, text: &str) -> String {
        text.to_owned()
    }

    /// `setBackground($color)`: does nothing.
    pub const fn set_background(&mut self, _color: Option<&str>) {}

    /// `setForeground($color)`: does nothing.
    pub const fn set_foreground(&mut self, _color: Option<&str>) {}

    /// `setOption($option)`: does nothing.
    pub const fn set_option(&mut self, _option: &str) {}

    /// `setOptions($options)`: does nothing.
    pub const fn set_options(&mut self, _options: &[&str]) {}

    /// `unsetOption($option)`: does nothing.
    pub const fn unset_option(&mut self, _option: &str) {}
}
