//! Port of Symfony\Component\Console\Tests\TerminalTest.php.
//!
//! `putenv()` and Terminal's caches are per thread here, so each test
//! starts with its own; the tests unset what they read and reset the
//! caches they set, as upstream's `tearDown()` does.
//!
//! The two `phpt` files of `Tests/phpt/terminal` are here too.
//!
//! Upstream: symfony/console Tests/TerminalTest.php

#![allow(clippy::expect_used, reason = "a panic is a test failure")]

use php2rs_rustfony_console::env::putenv;
use php2rs_rustfony_console::output::ansi_color_mode::AnsiColorMode;
use php2rs_rustfony_console::terminal::Terminal;
use rstest::rstest;

#[test]
fn test() {
    putenv("COLUMNS", Some("100"));
    putenv("LINES", Some("50"));
    let terminal = Terminal;
    assert_eq!(100, terminal.get_width());
    assert_eq!(50, terminal.get_height());

    putenv("COLUMNS", Some("120"));
    putenv("LINES", Some("60"));
    let terminal = Terminal;
    assert_eq!(120, terminal.get_width());
    assert_eq!(60, terminal.get_height());
}

#[test]
fn testZeroValues() {
    putenv("COLUMNS", Some("0"));
    putenv("LINES", Some("0"));

    let terminal = Terminal;

    assert_eq!(0, terminal.get_width());
    assert_eq!(0, terminal.get_height());
}

/// Upstream also reads the private properties that keep the dimensions.
#[test]
fn testDimensionsAreProbedOnlyOnce() {
    putenv("COLUMNS", None);
    putenv("LINES", None);

    let terminal = Terminal;
    let width = terminal.get_width();
    let height = terminal.get_height();

    assert_eq!(width, terminal.get_width());
    assert_eq!(height, terminal.get_height());
}

/// The variable that makes [`terminal_dimensions`] a script.
#[cfg(unix)]
const DIMENSIONS_VARIABLE: &str = "CONSOLE_TEST_TERMINAL_DIMENSIONS";

/// The script of the two `phpt` tests, which
/// [`terminal_without_a_tty_has_the_default_dimensions`] starts as a
/// process. Without the variable there is nothing to do.
#[cfg(unix)]
#[test]
fn terminal_dimensions() {
    if std::env::var_os(DIMENSIONS_VARIABLE).is_some() {
        println!(
            "\ndimensions: {}x{}",
            Terminal.get_width(),
            Terminal.get_height()
        );
    }
}

/// `closed_stdin.phpt` and `stdin_not_a_tty.phpt`: with a standard input
/// that is not a terminal, `stty` is not asked. The `stty` that the process
/// finds first gives other dimensions.
#[cfg(unix)]
#[rstest]
#[case::closed_stdin("exec \"$0\" \"$@\" <&-")]
#[case::stdin_not_a_tty("exec \"$0\" \"$@\" </dev/null")]
fn terminal_without_a_tty_has_the_default_dimensions(#[case] script: &str) {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = std::env::temp_dir().join(format!(
        "sf_console_stty_{}_{}",
        std::process::id(),
        script.len()
    ));
    std::fs::create_dir_all(&dir).expect("mkdir");
    let stty = dir.join("stty");
    std::fs::write(&stty, "#!/bin/sh\necho 'rows 12; columns 34;'\n").expect("write");
    std::fs::set_permissions(&stty, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let path = std::env::var("PATH").unwrap_or_default();

    let process = std::process::Command::new("/bin/sh")
        .args(["-c", script])
        .arg(std::env::current_exe().expect("this program"))
        .args(["--exact", "terminal::terminal_dimensions", "--nocapture"])
        .env(DIMENSIONS_VARIABLE, "1")
        .env("PATH", format!("{}:{path}", dir.display()))
        .env_remove("COLUMNS")
        .env_remove("LINES")
        .output()
        .expect("the process");
    std::fs::remove_dir_all(&dir).expect("rmdir");

    let output = String::from_utf8_lossy(&process.stdout);
    assert!(output.contains("\ndimensions: 80x50\n"), "{output}");
}

#[rstest]
#[case::truecolor(Some("truecolor"), None, AnsiColorMode::Ansi24)]
#[case::truecolor_upper(Some("TRUECOLOR"), None, AnsiColorMode::Ansi24)]
#[case::color_256(Some("somethingLike256Color"), None, AnsiColorMode::Ansi8)]
#[case::term_truecolor(None, Some("xterm-truecolor"), AnsiColorMode::Ansi24)]
#[case::term_truecolor_upper(None, Some("xterm-TRUECOLOR"), AnsiColorMode::Ansi24)]
#[case::term_256color(None, Some("xterm-256color"), AnsiColorMode::Ansi8)]
#[case::term_256color_upper(None, Some("xterm-256COLOR"), AnsiColorMode::Ansi8)]
#[case::none(None, None, Terminal::DEFAULT_COLOR_MODE)]
fn testGetColorMode(
    #[case] test_color_term: Option<&str>,
    #[case] test_term: Option<&str>,
    #[case] expected: AnsiColorMode,
) {
    Terminal::set_color_mode(None);
    putenv("COLORTERM", test_color_term);
    putenv("TERM", test_term);

    assert_eq!(expected, Terminal::get_color_mode());

    Terminal::set_color_mode(None);
}

#[test]
fn testSetColorMode() {
    Terminal::set_color_mode(None);
    putenv("COLORTERM", None);
    putenv("TERM", None);
    assert_eq!(Terminal::DEFAULT_COLOR_MODE, Terminal::get_color_mode());

    putenv("COLORTERM", Some("256color"));
    // Terminal color mode is cached at first call. Terminal cannot change during execution.
    assert_eq!(Terminal::DEFAULT_COLOR_MODE, Terminal::get_color_mode());

    // Force change by user.
    Terminal::set_color_mode(Some(AnsiColorMode::Ansi24));
    assert_eq!(AnsiColorMode::Ansi24, Terminal::get_color_mode());

    Terminal::set_color_mode(None);
}

#[rstest]
#[case::kitty_terminal(Some("kitty"), None, None, None, true)]
#[case::wezterm_terminal(Some("WezTerm"), None, None, None, true)]
#[case::ghostty_terminal(Some("ghostty"), None, None, None, true)]
#[case::other_terminal_program(Some("iTerm.app"), None, None, None, false)]
#[case::kitty_in_term(None, Some("xterm-kitty"), None, None, true)]
#[case::other_term(None, Some("xterm-256color"), None, None, false)]
#[case::ghostty_resources(None, None, Some("/some/path"), None, true)]
#[case::konsole(None, None, None, Some("22.12.3"), true)]
#[case::no_support(None, None, None, None, false)]
fn testSupportsKittyGraphics(
    #[case] term_program: Option<&str>,
    #[case] term: Option<&str>,
    #[case] ghostty_resources: Option<&str>,
    #[case] konsole_version: Option<&str>,
    #[case] expected: bool,
) {
    Terminal::set_kitty_graphics_support(None);
    putenv("TERM_PROGRAM", term_program);
    putenv("TERM", term);
    putenv("GHOSTTY_RESOURCES_DIR", ghostty_resources);
    putenv("KONSOLE_VERSION", konsole_version);

    assert_eq!(expected, Terminal::supports_kitty_graphics());

    Terminal::set_kitty_graphics_support(None);
}

#[rstest]
#[case::iterm_app(Some("iTerm.app"), true)]
#[case::other_terminal(Some("Terminal.app"), false)]
#[case::kitty(Some("kitty"), false)]
#[case::no_terminal_program(None, false)]
fn testSupportsITerm2Images(#[case] term_program: Option<&str>, #[case] expected: bool) {
    Terminal::set_iterm2_images_support(None);
    putenv("TERM_PROGRAM", term_program);

    assert_eq!(expected, Terminal::supports_iterm2_images());

    Terminal::set_iterm2_images_support(None);
}

#[test]
fn testSupportsImageProtocol() {
    Terminal::set_kitty_graphics_support(Some(false));
    Terminal::set_iterm2_images_support(Some(false));
    assert!(!Terminal::supports_image_protocol());

    Terminal::set_kitty_graphics_support(Some(true));
    Terminal::set_iterm2_images_support(Some(false));
    assert!(Terminal::supports_image_protocol());

    Terminal::set_kitty_graphics_support(Some(false));
    Terminal::set_iterm2_images_support(Some(true));
    assert!(Terminal::supports_image_protocol());

    Terminal::set_kitty_graphics_support(Some(true));
    Terminal::set_iterm2_images_support(Some(true));
    assert!(Terminal::supports_image_protocol());

    Terminal::set_kitty_graphics_support(None);
    Terminal::set_iterm2_images_support(None);
}

#[test]
fn testSetKittyGraphicsSupport() {
    Terminal::set_kitty_graphics_support(Some(true));
    assert!(Terminal::supports_kitty_graphics());

    Terminal::set_kitty_graphics_support(Some(false));
    assert!(!Terminal::supports_kitty_graphics());

    Terminal::set_kitty_graphics_support(None);
}

#[test]
fn testSetITerm2ImagesSupport() {
    Terminal::set_iterm2_images_support(Some(true));
    assert!(Terminal::supports_iterm2_images());

    Terminal::set_iterm2_images_support(Some(false));
    assert!(!Terminal::supports_iterm2_images());

    Terminal::set_iterm2_images_support(None);
}
