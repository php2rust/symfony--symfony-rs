//! Port of the `Color` tests.
//!
//! Upstream: symfony/console Tests/ColorTest.php

#![allow(
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::color::Color;
use php2rs_rustfony_console::output::ansi_color_mode::AnsiColorMode;
use php2rs_rustfony_console::terminal::Terminal;

type R = Result<(), ConsoleError>;

/// `Terminal::setColorMode($mode)`, and `setColorMode(null)` in `finally`.
struct ColorMode;

impl ColorMode {
    fn set(mode: AnsiColorMode) -> Self {
        Terminal::set_color_mode(Some(mode));
        Self
    }
}

impl Drop for ColorMode {
    fn drop(&mut self) {
        Terminal::set_color_mode(None);
    }
}

fn color(foreground: &str, background: &str, options: &[&str]) -> Result<Color, ConsoleError> {
    let options: Vec<String> = options.iter().map(|&option| option.to_owned()).collect();
    Color::new(foreground, background, &options)
}

#[test]
fn testAnsi4Colors() -> R {
    let c = color("", "", &[])?;
    assert_eq!(" ", c.apply(" "));

    let c = color("red", "yellow", &[])?;
    assert_eq!("\x1b[31;43m \x1b[39;49m", c.apply(" "));

    let c = color("bright-red", "bright-yellow", &[])?;
    assert_eq!("\x1b[91;103m \x1b[39;49m", c.apply(" "));

    let c = color("red", "yellow", &["underscore"])?;
    assert_eq!("\x1b[31;43;4m \x1b[39;49;24m", c.apply(" "));
    Ok(())
}

#[test]
fn testTrueColors() -> R {
    let _mode = ColorMode::set(AnsiColorMode::Ansi24);

    let c = color("#fff", "#000", &[])?;
    assert_eq!(
        "\x1b[38;2;255;255;255;48;2;0;0;0m \x1b[39;49m",
        c.apply(" ")
    );

    let c = color("#ffffff", "#000000", &[])?;
    assert_eq!(
        "\x1b[38;2;255;255;255;48;2;0;0;0m \x1b[39;49m",
        c.apply(" ")
    );
    Ok(())
}

#[test]
fn testDegradedTrueColorsToAnsi4() -> R {
    let _mode = ColorMode::set(AnsiColorMode::Ansi4);

    let c = color("#f00", "#ff0", &[])?;
    assert_eq!("\x1b[31;43m \x1b[39;49m", c.apply(" "));

    let c = color("#c0392b", "#f1c40f", &[])?;
    assert_eq!("\x1b[31;43m \x1b[39;49m", c.apply(" "));
    Ok(())
}

#[test]
fn testDegradedTrueColorsToAnsi8() -> R {
    let _mode = ColorMode::set(AnsiColorMode::Ansi8);

    let c = color("#f57255", "#8993c0", &[])?;
    assert_eq!("\x1b[38;5;210;48;5;146m \x1b[39;49m", c.apply(" "));

    let c = color("#000000", "#ffffff", &[])?;
    assert_eq!("\x1b[38;5;16;48;5;231m \x1b[39;49m", c.apply(" "));
    Ok(())
}
