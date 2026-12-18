//! Upstream: symfony/tui Tests/KeySequenceParserTest.php
//!
//! Tests for `KeySequenceParser` which converts human-readable key notation
//! to terminal escape sequences.

use rstest::rstest;

use crate::key_sequence_parser::KeySequenceParser;

#[rstest]
#[case::enter("<Enter>", b"\r")]
#[case::return_("<Return>", b"\r")]
#[case::escape("<Escape>", b"\x1b")]
#[case::esc("<Esc>", b"\x1b")]
#[case::tab("<Tab>", b"\t")]
#[case::shift_tab("<Shift+Tab>", b"\x1b[Z")]
#[case::backspace("<Backspace>", b"\x7f")]
#[case::up_arrow("<Up>", b"\x1b[A")]
#[case::down_arrow("<Down>", b"\x1b[B")]
#[case::right_arrow("<Right>", b"\x1b[C")]
#[case::left_arrow("<Left>", b"\x1b[D")]
#[case::home("<Home>", b"\x1b[H")]
#[case::end("<End>", b"\x1b[F")]
#[case::page_up("<PageUp>", b"\x1b[5~")]
#[case::page_down("<PageDown>", b"\x1b[6~")]
#[case::delete("<Delete>", b"\x1b[3~")]
#[case::ctrl_a("<Ctrl+A>", b"\x01")]
#[case::ctrl_c("<Ctrl+C>", b"\x03")]
#[case::ctrl_e("<Ctrl+E>", b"\x05")]
#[case::ctrl_k("<Ctrl+K>", b"\x0b")]
#[case::ctrl_u("<Ctrl+U>", b"\x15")]
#[case::ctrl_w("<Ctrl+W>", b"\x17")]
#[case::ctrl_y("<Ctrl+Y>", b"\x19")]
#[case::ctrl_minus("<Ctrl+->", b"\x1f")]
#[case::alt_left("<Alt+Left>", b"\x1bb")]
#[case::alt_right("<Alt+Right>", b"\x1bf")]
#[case::alt_backspace("<Alt+Backspace>", b"\x1b\x7f")]
#[case::alt_d("<Alt+D>", b"\x1bd")]
#[case::shift_enter("<Shift+Enter>", b"\x1b[27;2;13~")]
#[case::multiple_keys("<Down><Down>", b"\x1b[B\x1b[B")]
#[case::escape_then_down("<Escape><Down>", b"\x1b\x1b[B")]
#[case::mixed_text_and_keys("hello<Enter>", b"hello\r")]
#[case::plain_text("hello world", b"hello world")]
#[case::backspace_sequence("<Backspace><Backspace>", b"\x7f\x7f")]
#[case::complex_sequence("<Ctrl+A>hello<Enter>", b"\x01hello\r")]
fn testParseKeys(#[case] input: &str, #[case] expected: &[u8]) {
    assert_eq!(expected, KeySequenceParser::parse_keys(input).as_slice());
}

#[test]
fn testGetKeyMap() {
    let key_map = KeySequenceParser::get_key_map();

    assert_eq!(b"\r", key_map["<Enter>"]);
    assert_eq!(b"\x1b", key_map["<Escape>"]);
    assert_eq!(b"\x1b[B", key_map["<Down>"]);
}
