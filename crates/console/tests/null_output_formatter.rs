//! Port of the `NullOutputFormatter` and `NullOutputFormatterStyle` tests.
//!
//! Upstream: symfony/console Tests/Formatter/NullOutputFormatterTest.php Tests/Formatter/NullOutputFormatterStyleTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_rustfony_console::formatter::null_output_formatter::NullOutputFormatter;
use php2rs_rustfony_console::formatter::null_output_formatter_style::NullOutputFormatterStyle;
use php2rs_rustfony_console::formatter::output_formatter_style::OutputFormatterStyle;

// NullOutputFormatterTest

#[test]
fn testFormat() {
    let formatter = NullOutputFormatter::new();

    assert_eq!(
        None,
        formatter.format(Some("this message will be destroyed"))
    );
}

/// `assertSame($style, $formatter->getStyle('null'))`: the formatter
/// keeps one style (a zero-sized one: its address says nothing, so the
/// test checks that the formatter holds it after the first call).
#[test]
fn testGetStyle() {
    let mut formatter = NullOutputFormatter::new();
    // assertInstanceof(NullOutputFormatterStyle::class): the type says it
    let style: NullOutputFormatterStyle = *formatter.get_style("null");
    assert_eq!(Some(&style), formatter.style());
    assert_eq!(style, *formatter.get_style("null"));
}

/// `assertNotSame($style, $formatter->getStyle('null'))`: the style given
/// is dropped (a red style would color the text); `getStyle()` gives the
/// null style.
#[test]
fn testSetStyle() -> Result<(), php2rs_rustfony_console::ConsoleError> {
    let mut formatter = NullOutputFormatter::new();
    let style = OutputFormatterStyle::new(Some("red"), None, &[])?;
    let applied = style.apply("foo");
    formatter.set_style("null", style);
    assert_ne!(applied, formatter.get_style("null").apply("foo"));
    Ok(())
}

#[test]
fn testHasStyle() {
    let formatter = NullOutputFormatter::new();
    assert!(!formatter.has_style("null"));
}

#[test]
fn testIsDecorated() {
    let formatter = NullOutputFormatter::new();
    assert!(!formatter.is_decorated());
}

#[test]
fn testSetDecorated() {
    let mut formatter = NullOutputFormatter::new();
    formatter.set_decorated(true);
    assert!(!formatter.is_decorated());
}

// NullOutputFormatterStyleTest

#[test]
fn testApply() {
    let style = NullOutputFormatterStyle::new();

    assert_eq!("foo", style.apply("foo"));
}

#[test]
fn testSetForeground() {
    let mut style = NullOutputFormatterStyle::new();
    style.set_foreground(Some("black"));
    assert_eq!("foo", style.apply("foo"));
}

#[test]
fn testSetBackground() {
    let mut style = NullOutputFormatterStyle::new();
    style.set_background(Some("blue"));
    assert_eq!("foo", style.apply("foo"));
}

#[test]
fn testOptions() {
    let mut style = NullOutputFormatterStyle::new();

    style.set_options(&["reverse", "conceal"]);
    assert_eq!("foo", style.apply("foo"));

    style.set_option("bold");
    assert_eq!("foo", style.apply("foo"));

    style.unset_option("reverse");
    assert_eq!("foo", style.apply("foo"));
}
