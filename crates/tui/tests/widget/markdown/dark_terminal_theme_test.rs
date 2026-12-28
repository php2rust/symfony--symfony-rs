//! Upstream: symfony/tui Tests/Widget/Markdown/DarkTerminalThemeTest.php

use php2rs_rustfony_tui::widget::markdown::{DarkTerminalTheme, TerminalTheme, TokenType};
use rstest::rstest;

#[rstest]
#[case::no_color(b"plain text", b"plain text")]
#[case::one_color(b"\x1b[38;2;1;2;3ma\x1b[39m b", b"\x1b[38;2;1;2;3ma\x1b[39m b")]
#[case::nested_colors(
    b"\x1b[38;2;1;1;1ma \x1b[38;2;2;2;2mb \x1b[38;2;3;3;3mc\x1b[39m d\x1b[39m e\x1b[39m f",
    b"\x1b[38;2;1;1;1ma \x1b[38;2;2;2;2mb \x1b[38;2;3;3;3mc\x1b[38;2;2;2;2m d\x1b[38;2;1;1;1m e\x1b[39m f"
)]
#[case::unbalanced_close(
    b"a\x1b[39m \x1b[38;2;1;2;3mb\x1b[39m\x1b[39m c",
    b"a\x1b[39m \x1b[38;2;1;2;3mb\x1b[39m\x1b[39m c"
)]
#[case::injection_markers("a❿b❿".as_bytes(), b"ab")]
fn testEscapeRestoresTheColorOfTheParentToken(#[case] content: &[u8], #[case] expected: &[u8]) {
    assert_eq!(expected.to_vec(), DarkTerminalTheme.escape(content));
}

#[test]
fn testAfterClosesOnlyTheColorsOfBefore() {
    let theme = DarkTerminalTheme;

    assert_eq!(b"\x1b[39m".to_vec(), theme.after(TokenType::Comment));
    assert_eq!(Vec::<u8>::new(), theme.before(TokenType::Injection));
    assert_eq!(Vec::<u8>::new(), theme.after(TokenType::Injection));
}
