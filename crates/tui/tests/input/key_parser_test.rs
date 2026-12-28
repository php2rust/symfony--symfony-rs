//! Upstream: symfony/tui Tests/Input/KeyParserTest.php

use php2rs_rustfony_tui::input::{KeyEventType, KeyParser, key};
use rstest::rstest;

/// `$this->parser->parse($data)['key']`.
fn key_of(parser: &KeyParser, data: &[u8]) -> Option<String> {
    parser
        .parse(data)
        .map(|parsed| String::from_utf8_lossy(&parsed.key).into_owned())
}

/// A parser with the Kitty protocol active.
fn kitty() -> KeyParser {
    let parser = KeyParser::new();
    parser.set_kitty_protocol_active(true);
    parser
}

#[rstest]
#[case::enter_cr(b"\r", key::ENTER)]
#[case::enter_lf(b"\n", key::ENTER)]
#[case::escape(b"\x1b", key::ESCAPE)]
#[case::tab(b"\t", key::TAB)]
#[case::backspace(b"\x7f", key::BACKSPACE)]
#[case::ctrl_c(b"\x03", "ctrl+c")]
#[case::ctrl_a(b"\x01", "ctrl+a")]
#[case::alt_x(b"\x1bx", "alt+x")]
#[case::printable_a(b"a", "a")]
#[case::printable_upper_z(b"Z", "Z")]
#[case::digit_0(b"0", "0")]
#[case::digit_1(b"1", "1")]
#[case::digit_9(b"9", "9")]
#[case::alt_1_legacy(b"\x1b1", "alt+1")]
#[case::alt_dot_legacy(b"\x1b.", "alt+.")]
#[case::alt_comma_legacy(b"\x1b,", "alt+,")]
#[case::alt_plus_legacy(b"\x1b+", "alt++")]
#[case::alt_double_quote_legacy(b"\x1b\"", "alt+\"")]
fn testParseKey(#[case] input: &[u8], #[case] expected_key: &str) {
    assert_eq!(
        key_of(&KeyParser::new(), input).as_deref(),
        Some(expected_key)
    );
}

#[rstest]
// Arrow keys (CSI)
#[case::up_csi(b"\x1b[A", key::UP)]
#[case::down_csi(b"\x1b[B", key::DOWN)]
#[case::right_csi(b"\x1b[C", key::RIGHT)]
#[case::left_csi(b"\x1b[D", key::LEFT)]
// Arrow keys (SS3)
#[case::up_ss3(b"\x1bOA", key::UP)]
#[case::down_ss3(b"\x1bOB", key::DOWN)]
#[case::right_ss3(b"\x1bOC", key::RIGHT)]
#[case::left_ss3(b"\x1bOD", key::LEFT)]
// Home/End
#[case::home_csi_h(b"\x1b[H", key::HOME)]
#[case::end_csi_f(b"\x1b[F", key::END)]
#[case::home_csi_1(b"\x1b[1~", key::HOME)]
#[case::end_csi_4(b"\x1b[4~", key::END)]
// Page Up/Down
#[case::page_up(b"\x1b[5~", key::PAGE_UP)]
#[case::page_down(b"\x1b[6~", key::PAGE_DOWN)]
// Delete
#[case::delete(b"\x1b[3~", key::DELETE)]
// Function keys
#[case::f1(b"\x1bOP", key::F1)]
#[case::f2(b"\x1bOQ", key::F2)]
#[case::f3(b"\x1bOR", key::F3)]
#[case::f4(b"\x1bOS", key::F4)]
// Modified arrows
#[case::ctrl_right(b"\x1b[1;5C", &key::ctrl("right"))]
#[case::ctrl_left(b"\x1b[1;5D", &key::ctrl("left"))]
#[case::alt_right(b"\x1b[1;3C", &key::alt("right"))]
#[case::alt_left(b"\x1b[1;3D", &key::alt("left"))]
// Digit keys
#[case::digit_0(b"0", "0")]
#[case::digit_1(b"1", "1")]
#[case::digit_5(b"5", "5")]
#[case::digit_9(b"9", "9")]
#[case::alt_1_legacy(b"\x1b1", "alt+1")]
#[case::alt_9_legacy(b"\x1b9", "alt+9")]
#[case::alt_dot_legacy(b"\x1b.", "alt+.")]
#[case::alt_comma_legacy(b"\x1b,", "alt+,")]
#[case::alt_slash_legacy(b"\x1b/", "alt+/")]
#[case::alt_equals_legacy(b"\x1b=", "alt+=")]
#[case::double_quote(b"\"", "\"")]
#[case::alt_double_quote_legacy(b"\x1b\"", "alt+\"")]
// ModifyOtherKeys
#[case::shift_enter(b"\x1b[27;2;13~", "shift+enter")]
fn testMatchesKey(#[case] input: &[u8], #[case] expected_key: &str) {
    assert!(KeyParser::new().matches(input, expected_key));
}

#[rstest]
#[case::plain_key_a(b"\x1b[97u", "a")]
#[case::ctrl_a(b"\x1b[97;5u", "ctrl+a")]
#[case::digit_1(b"\x1b[49u", "1")]
#[case::ctrl_1(b"\x1b[49;5u", "ctrl+1")]
#[case::ctrl_double_quote(b"\x1b[34;5u", "ctrl+\"")]
#[case::newline_as_shift_enter(b"\n", "shift+enter")]
#[case::keypad_0(b"\x1b[57399u", "0")]
#[case::keypad_9(b"\x1b[57408u", "9")]
#[case::keypad_decimal(b"\x1b[57409u", ".")]
#[case::keypad_add(b"\x1b[57413u", "+")]
#[case::keypad_separator(b"\x1b[57416u", ",")]
#[case::keypad_left(b"\x1b[57417u", "left")]
#[case::keypad_page_down(b"\x1b[57422u", "page_down")]
#[case::keypad_delete(b"\x1b[57426u", "delete")]
#[case::ctrl_keypad_home(b"\x1b[57423;5u", "ctrl+home")]
fn testParseKittyProtocol(#[case] input: &[u8], #[case] expected_key: &str) {
    assert_eq!(key_of(&kitty(), input).as_deref(), Some(expected_key));
}

#[test]
fn testMatchesKittyKeypadKeysAsTheKeysTheyStandFor() {
    let parser = kitty();

    assert!(parser.matches(b"\x1b[57400u", "1"));
    assert!(parser.matches(b"\x1b[57410u", "/"));
    assert!(parser.matches(b"\x1b[57417u", "left"));
    assert!(parser.matches(b"\x1b[57419;5u", "ctrl+up"));
    assert!(parser.matches(b"\x1b[57426u", "delete"));
    assert!(!parser.matches(b"\x1b[57417u", "right"));
}

#[rstest]
#[case::keypad_1(b"\x1b[57400u", Some("1"))]
#[case::keypad_0_with_num_lock(b"\x1b[57399;129u", Some("0"))]
#[case::keypad_multiply(b"\x1b[57411u", Some("*"))]
#[case::keypad_equal(b"\x1b[57415u", Some("="))]
#[case::keypad_5_repeat(b"\x1b[57404;1:2u", Some("5"))]
#[case::keypad_5_release(b"\x1b[57404;1:3u", None)]
#[case::ctrl_keypad_1(b"\x1b[57400;5u", None)]
#[case::alt_keypad_1(b"\x1b[57400;3u", None)]
#[case::keypad_left(b"\x1b[57417u", None)]
#[case::keypad_enter(b"\x1b[57414u", None)]
#[case::shifted_letter(b"\x1b[97:65;2u", Some("A"))]
#[case::escape(b"\x1b[27u", None)]
#[case::c1_control(b"\x1b[155u", None)]
#[case::not_a_kitty_sequence(b"1", None)]
#[case::shifted_letter_in_the_xterm_format(b"\x1b[27;2;69~", Some("E"))]
#[case::shifted_symbol_in_the_xterm_format(b"\x1b[27;2;34~", Some("\""))]
#[case::non_ascii_letter_in_the_xterm_format(b"\x1b[27;2;201~", Some("É"))]
#[case::ctrl_letter_in_the_xterm_format(b"\x1b[27;5;101~", None)]
#[case::alt_letter_in_the_xterm_format(b"\x1b[27;3;101~", None)]
#[case::shift_enter_in_the_xterm_format(b"\x1b[27;2;13~", None)]
#[case::shift_backspace_in_the_xterm_format(b"\x1b[27;2;127~", None)]
#[case::c1_control_in_the_xterm_format(b"\x1b[27;2;155~", None)]
fn testDecodePrintable(#[case] input: &[u8], #[case] expected: Option<&str>) {
    assert_eq!(
        KeyParser::new().decode_printable(input).as_deref(),
        expected
    );
}

#[test]
fn testMatchesLegacyAltSymbols() {
    let parser = KeyParser::new();
    assert!(parser.matches(b"\x1b.", "alt+."));
    assert!(parser.matches(b"\x1b,", "alt+,"));
    assert!(parser.matches(b"\x1b/", "alt+/"));
    assert!(!parser.matches(b"\x1b.", "alt+,"));

    // With the Kitty protocol, Alt+. is a CSI u sequence
    parser.set_kitty_protocol_active(true);
    assert!(!parser.matches(b"\x1b.", "alt+."));
    assert!(parser.matches(b"\x1b[46;3u", "alt+."));
    assert!(parser.matches(b"\x1b[34;3u", "alt+\""));
}

#[test]
fn testMatchesNormalizesModifierOrder() {
    let parser = KeyParser::new();
    let _result = parser.parse(b"\x1b[97;5u"); // Ctrl+A in Kitty
    parser.set_kitty_protocol_active(true);

    // Both orders should match
    assert!(parser.matches(b"\x1b[97;5u", "ctrl+a"));
}

#[test]
fn testMatchesHandlesAliases() {
    let parser = KeyParser::new();
    assert!(parser.matches(b"\x1b", "escape"));
    assert!(parser.matches(b"\x1b", "esc"));
    assert!(parser.matches(b"\r", "enter"));
    assert!(parser.matches(b"\r", "return"));
}

#[test]
fn testParseEmptyString() {
    assert_eq!(KeyParser::new().parse(b""), None);
}

#[test]
fn testAltBackspaceVariants() {
    let parser = KeyParser::new();

    // Legacy: ESC + DEL (0x7F)
    assert!(parser.matches(b"\x1b\x7f", "alt+backspace"));
    assert_eq!(
        key_of(&parser, b"\x1b\x7f").as_deref(),
        Some("alt+backspace")
    );

    // Legacy: ESC + BS (0x08)
    assert!(parser.matches(b"\x1b\x08", "alt+backspace"));
    assert_eq!(
        key_of(&parser, b"\x1b\x08").as_deref(),
        Some("alt+backspace")
    );

    // Kitty: codepoint 127, modifier 3 (alt)
    parser.set_kitty_protocol_active(true);
    assert!(parser.matches(b"\x1b[127;3u", "alt+backspace"));

    // Plain backspace should NOT match alt+backspace
    assert!(!parser.matches(b"\x7f", "alt+backspace"));
    assert!(!parser.matches(b"\x08", "alt+backspace"));
}

#[test]
fn testIsKeyRelease() {
    // Event type 3 = release
    assert!(kitty().is_key_release(b"\x1b[97;1:3u"));
}

#[test]
fn testIsKeyRepeat() {
    // Event type 2 = repeat
    assert!(kitty().is_key_repeat(b"\x1b[97;1:2u"));
}

#[test]
fn testDigitKeysDoNotCrossMatch() {
    let parser = KeyParser::new();
    assert!(!parser.matches(b"1", "2"));
    assert!(!parser.matches(b"1", "a"));
    assert!(!parser.matches(b"a", "1"));
}

/// On non-US layouts (e.g. AZERTY), the Kitty protocol reports both the
/// logical key (codepoint) and the US QWERTY physical position
/// (baseLayoutKey). Keybindings must resolve using the logical key so
/// that Ctrl+W triggers "delete word backward", not "suspend" (Ctrl+Z).
#[test]
fn testKittyBaseLayoutKeyIsIgnoredForMatching() {
    let parser = kitty();

    // AZERTY Ctrl+W: codepoint=119 ('w'), baseLayoutKey=122 ('z'), modifier=ctrl
    let ctrl_w = b"\x1b[119::122;5u";

    // Must match ctrl+w (the logical key)
    assert!(parser.matches(ctrl_w, "ctrl+w"));

    // Must NOT match ctrl+z (the physical US QWERTY position)
    assert!(!parser.matches(ctrl_w, "ctrl+z"));
}

/// On non-US layouts, `parse()` must return the logical key name, not the
/// US QWERTY physical position.
#[test]
fn testKittyBaseLayoutKeyIsIgnoredForParsing() {
    let parser = kitty();

    // AZERTY Ctrl+W: codepoint=119 ('w'), baseLayoutKey=122 ('z')
    assert_eq!(
        key_of(&parser, b"\x1b[119::122;5u").as_deref(),
        Some("ctrl+w")
    );

    // AZERTY Ctrl+Z: codepoint=122 ('z'), baseLayoutKey=119 ('w')
    assert_eq!(
        key_of(&parser, b"\x1b[122::119;5u").as_deref(),
        Some("ctrl+z")
    );
}

#[rstest]
#[case::russian_ctrl_c(b"\x1b[1089::99;5u", "ctrl+c")]
#[case::russian_alt_b(b"\x1b[1080::98;3u", "alt+b")]
#[case::russian_shift_ctrl_k(b"\x1b[1083:1051:107;6u", "shift+ctrl+k")]
#[case::russian_ctrl_close_bracket(b"\x1b[1098::93;5u", "ctrl+]")]
#[case::greek_ctrl_c_with_caps_lock(b"\x1b[968::99;69u", "ctrl+c")]
#[case::hebrew_ctrl_c(b"\x1b[1489::99;5u", "ctrl+c")]
#[case::thai_ctrl_n_typed_with_a_vowel_sign(b"\x1b[3639::110;5u", "ctrl+n")]
#[case::persian_ctrl_1(b"\x1b[1777::49;5u", "ctrl+1")]
fn testKeyOfANonLatinLayoutStandsForItsPhysicalPosition(
    #[case] sequence: &[u8],
    #[case] key_id: &str,
) {
    let parser = KeyParser::new();
    assert_eq!(key_of(&parser, sequence).as_deref(), Some(key_id));
    assert!(parser.matches(sequence, key_id));
}

#[rstest]
#[case::dvorak_ctrl_k(b"\x1b[107::118;5u", "ctrl+v")]
#[case::dvorak_ctrl_slash(b"\x1b[47::91;5u", "ctrl+[")]
#[case::azerty_ctrl_e_acute(b"\x1b[233::50;5u", "ctrl+2")]
#[case::qwertz_ctrl_o_umlaut(b"\x1b[246::59;5u", "ctrl+;")]
#[case::azerty_ctrl_superscript_two(b"\x1b[178::96;5u", "ctrl+`")]
#[case::dead_acute_accent(b"\x1b[769::39;5u", "ctrl+'")]
#[case::f13(b"\x1b[57376::99;5u", "ctrl+c")]
fn testKeyOfALatinLayoutDoesNotStandForItsPhysicalPosition(
    #[case] sequence: &[u8],
    #[case] physical_key_id: &str,
) {
    let parser = KeyParser::new();
    assert!(!parser.matches(sequence, physical_key_id));
    assert_ne!(key_of(&parser, sequence).as_deref(), Some(physical_key_id));
}

#[test]
fn testLetterOfANonLatinLayoutStillTypesItself() {
    let parser = KeyParser::new();
    assert_eq!(
        parser.decode_printable(b"\x1b[1089::99u").as_deref(),
        Some("с")
    );
    assert_eq!(
        parser.decode_printable(b"\x1b[1089:1057:99;2u").as_deref(),
        Some("С")
    );
    assert_eq!(parser.decode_printable(b"\x1b[1089::99;5u"), None);

    assert!(!parser.matches(b"\x1b[1089::99u", "c"));
    assert!(!parser.matches(b"\x1b[1089:1057:99;2u", "shift+c"));
}

#[test]
fn testShiftedDigitsAndSymbolsDoNotMatchTheUnshiftedKey() {
    let parser = KeyParser::new();
    assert!(!parser.matches(b"1", "shift+1"));
    assert!(!parser.matches(b"-", "shift+-"));
    assert!(!parser.matches(b"/", "shift+/"));
}

#[test]
fn testShiftedLettersStillMatchTheUppercaseByte() {
    let parser = KeyParser::new();
    assert!(parser.matches(b"A", "shift+a"));
    assert!(!parser.matches(b"a", "shift+a"));
}

#[test]
fn testUnnameableModifierIsNotReportedAsAnUnmodifiedKey() {
    let parser = kitty();

    // Modifier value 257 sets bit 256, which the protocol does not define.
    assert_eq!(parser.parse(b"\x1b[97;257u"), None);
    assert!(!parser.matches(b"\x1b[97;257u", "a"));
}

#[rstest]
#[case::super_c(b"\x1b[99;9u", "super+c", &["super"])]
#[case::super_c_with_caps_lock(b"\x1b[99;73u", "super+c", &["super"])]
#[case::shift_super_z(b"\x1b[122;10u", "shift+super+z", &["shift", "super"])]
#[case::ctrl_alt_super_a(b"\x1b[97;15u", "ctrl+alt+super+a", &["ctrl", "alt", "super"])]
#[case::hyper_a(b"\x1b[97;17u", "hyper+a", &["hyper"])]
#[case::meta_a(b"\x1b[97;33u", "meta+a", &["meta"])]
#[case::super_left(b"\x1b[1;9D", "super+left", &["super"])]
#[case::super_enter(b"\x1b[13;9u", "super+enter", &["super"])]
#[case::super_backspace(b"\x1b[127;9u", "super+backspace", &["super"])]
#[case::super_delete(b"\x1b[3;9~", "super+delete", &["super"])]
#[case::super_slash(b"\x1b[47;9u", "super+/", &["super"])]
#[case::super_plus(b"\x1b[43;9u", "super++", &["super"])]
#[case::super_double_quote(b"\x1b[34;9u", "super+\"", &["super"])]
// As Ghostty sends them on an AZERTY layout, with the base layout key
#[case::super_z_with_a_base_layout_key(b"\x1b[122::119;9u", "super+z", &["super"])]
#[case::shift_super_z_with_shifted_and_base_layout_keys(b"\x1b[122:90:119;10u", "shift+super+z", &["shift", "super"])]
fn testSuperHyperAndMetaAreParsed(
    #[case] input: &[u8],
    #[case] expected_key: &str,
    #[case] expected_modifiers: &[&str],
) {
    let parser = kitty();

    let result = parser.parse(input).unwrap();
    assert_eq!(expected_key.as_bytes(), result.key);
    let modifiers: Vec<&str> = result
        .modifiers
        .iter()
        .map(|modifier| std::str::from_utf8(modifier).unwrap())
        .collect();
    assert_eq!(expected_modifiers, modifiers);
    assert!(parser.matches(input, expected_key));
}

#[test]
fn testSuperKeyIdDoesNotMatchTheBareKey() {
    let parser = kitty();

    assert!(!parser.matches(b"c", "super+c"));
    assert!(!parser.matches(b"\x1b[99u", "super+c"));
    assert!(!parser.matches(b"\x03", "super+c"));
    assert!(!parser.matches(b"\x1b[99;5u", "super+c"));
    assert!(!parser.matches(b"\x1b[99;9u", "c"));
    assert!(!parser.matches(b"\x1b[99;9u", "ctrl+c"));
    assert!(!parser.matches(b"\x1b[1;3D", "alt+super+left"));
}

#[test]
fn testSuperMatchesTheKeypadEnterAndModifiedFunctionKeys() {
    let parser = KeyParser::new();

    assert!(parser.matches(b"\x1b[57414;9u", "super+enter"));
    assert!(parser.matches(b"\x1b[1;9P", "super+f1"));
    assert!(parser.matches(b"\x1b[15;9~", "super+f5"));
    assert!(!parser.matches(b"\x1b[15~", "super+f5"));
}

#[test]
fn testSuperFunctionKeyIsParsedAndMatchesRepeatsAndLockModifiers() {
    let parser = KeyParser::new();

    assert_eq!(key_of(&parser, b"\x1b[1;9P").as_deref(), Some("super+f1"));
    assert_eq!(key_of(&parser, b"\x1b[15;9~").as_deref(), Some("super+f5"));
    // Repeat event
    assert!(parser.matches(b"\x1b[1;9:2P", "super+f1"));
    assert!(parser.matches(b"\x1b[15;9:2~", "super+f5"));
    // Caps Lock (64) and Num Lock (128) are ignored
    assert!(parser.matches(b"\x1b[1;73P", "super+f1"));
    assert!(parser.matches(b"\x1b[15;137~", "super+f5"));
}

#[test]
fn testUnknownModifierInAKeyIdMatchesNothing() {
    let parser = KeyParser::new();

    assert!(!parser.matches(b"c", "cmd+c"));
    assert!(!parser.matches(b"\x1b[99;9u", "cmd+c"));
    assert!(!parser.matches(b"c", "foo+c"));
}

#[test]
fn testSuperKeyIdNamingAKeyTheParserDoesNotNameMatchesNothing() {
    let parser = kitty();

    assert!(!parser.matches(b"\x1b[57414;9u", "super+kp_enter"));
    assert!(!parser.matches(b"\x1b[32;9u", "super+ "));
}

#[test]
fn testLockModifiersAreStillIgnored() {
    let parser = kitty();

    // Caps Lock (64) and Num Lock (128) are reported but carry no key id.
    let result = parser.parse(b"\x1b[97;65u").unwrap();
    assert_eq!(result.key, b"a");
    assert_eq!(result.modifiers, Vec::<Vec<u8>>::new());
}

#[test]
fn testPlusKeyIsReportedWithoutModifiers() {
    let result = KeyParser::new().parse(b"+").unwrap();

    assert_eq!(result.key, b"+");
    assert_eq!(result.modifiers, Vec::<Vec<u8>>::new());
}

#[test]
fn testModifiedPlusKeyKeepsThePlusAsTheKey() {
    let parser = kitty();

    let result = parser.parse(b"\x1b[43;5u").unwrap();
    assert_eq!(result.key, b"ctrl++");
    assert_eq!(result.modifiers, [b"ctrl"]);

    let result = parser.parse(b"\x1b[43;4u").unwrap();
    assert_eq!(result.key, b"shift+alt++");
    assert_eq!(result.modifiers, [b"shift".as_slice(), b"alt"]);
}

#[test]
fn testModifiedPlusKeyCanBeBound() {
    let parser = kitty();

    assert!(parser.matches(b"\x1b[43;5u", "ctrl++"));
    assert!(!parser.matches(b"\x1b[43;5u", "ctrl+a"));
    assert!(!parser.matches(b"\x1b[97;5u", "ctrl++"));
}

#[test]
fn testCtrlAltLetterMatchesBothEncodingsWithoutTheKittyFlag() {
    let parser = KeyParser::new();

    // A CSI u sequence is parsed whether or not the flag is set, so both
    // encodings have to match, as they do for alt and ctrl on their own.
    assert_eq!(
        key_of(&parser, b"\x1b[97;7u").as_deref(),
        Some("ctrl+alt+a")
    );

    assert!(parser.matches(b"\x1b\x01", "ctrl+alt+a"));
    assert!(parser.matches(b"\x1b[97;7u", "ctrl+alt+a"));
    assert!(!parser.matches(b"\x1b[98;7u", "ctrl+alt+a"));
    assert!(!parser.matches(b"\x1b[97;5u", "ctrl+alt+a"));
}

#[test]
fn testAltShiftLetterIsEscFollowedByTheUppercaseLetterWithoutTheKittyProtocol() {
    let parser = KeyParser::new();
    assert_eq!(key_of(&parser, b"\x1bP").as_deref(), Some("shift+alt+p"));
    assert!(parser.matches(b"\x1bP", "alt+shift+p"));
    assert!(!parser.matches(b"\x1bP", "alt+p"));
    assert!(!parser.matches(b"\x1bp", "alt+shift+p"));
    assert!(!parser.matches(b"\x1b1", "alt+shift+1"));

    // Some terminals send these two for Alt+Left and Alt+Right
    assert_eq!(key_of(&parser, b"\x1bB").as_deref(), Some("alt+left"));
    assert!(parser.matches(b"\x1bB", "alt+left"));
    assert!(parser.matches(b"\x1bB", "alt+shift+b"));

    parser.set_kitty_protocol_active(true);
    assert_eq!(parser.parse(b"\x1bP"), None);
    assert!(!parser.matches(b"\x1bP", "alt+shift+p"));
}

#[test]
fn testModifiedEscapeMatchesWhatParseNames() {
    let parser = KeyParser::new();
    assert_eq!(
        key_of(&parser, b"\x1b[27;5u").as_deref(),
        Some("ctrl+escape")
    );
    assert!(parser.matches(b"\x1b[27;5u", "ctrl+escape"));
    assert!(parser.matches(b"\x1b[27;5u", "ctrl+esc"));
    assert!(parser.matches(b"\x1b[27;2u", "shift+escape"));
    assert!(parser.matches(b"\x1b[27;7u", "ctrl+alt+escape"));
    // Repeat event and Caps Lock
    assert!(parser.matches(b"\x1b[27;3:2u", "alt+escape"));
    assert!(parser.matches(b"\x1b[27;69u", "ctrl+escape"));

    assert!(!parser.matches(b"\x1b[27;5:3u", "ctrl+escape"));
    assert!(!parser.matches(b"\x1b[27;5u", "escape"));
    assert!(!parser.matches(b"\x1b[27;5u", "alt+escape"));
    assert!(!parser.matches(b"\x1b", "ctrl+escape"));
    // Also two escape presses, so it stays unnamed as a modified escape
    assert!(!parser.matches(b"\x1b\x1b", "alt+escape"));
}

/// xterm's modifyOtherKeys form reports every modifier through the same
/// `CSI 27 ; mods ; keycode ~` shape, not just shift and alt.
#[rstest]
#[case::enter(b"\x1b[27;1;13~", "enter")]
#[case::shift_enter(b"\x1b[27;2;13~", "shift+enter")]
#[case::alt_enter(b"\x1b[27;3;13~", "alt+enter")]
#[case::ctrl_enter(b"\x1b[27;5;13~", "ctrl+enter")]
#[case::ctrl_shift_enter(b"\x1b[27;6;13~", "ctrl+shift+enter")]
#[case::ctrl_alt_enter(b"\x1b[27;7;13~", "ctrl+alt+enter")]
fn testModifyOtherKeysEnter(#[case] sequence: &[u8], #[case] key_id: &str) {
    assert!(KeyParser::new().matches(sequence, key_id));
}

#[rstest]
#[case::ctrl_c(b"\x1b[27;5;99~", "ctrl+c")]
#[case::alt_b(b"\x1b[27;3;98~", "alt+b")]
#[case::alt_dot(b"\x1b[27;3;46~", "alt+.")]
#[case::ctrl_minus(b"\x1b[27;5;45~", "ctrl+-")]
#[case::shift_tab(b"\x1b[27;2;9~", "shift+tab")]
#[case::shift_space(b"\x1b[27;2;32~", "shift+space")]
#[case::shift_backspace(b"\x1b[27;2;127~", "shift+backspace")]
#[case::ctrl_escape(b"\x1b[27;5;27~", "ctrl+escape")]
#[case::shifted_letter(b"\x1b[27;2;69~", "shift+e")]
#[case::shifted_letter_with_ctrl(b"\x1b[27;6;75~", "shift+ctrl+k")]
#[case::shifted_letter_in_the_csi_u_format(b"\x1b[75;6u", "shift+ctrl+k")]
fn testModifyOtherKeys(#[case] sequence: &[u8], #[case] key_id: &str) {
    let parser = KeyParser::new();
    assert!(parser.matches(sequence, key_id));
    assert_eq!(key_of(&parser, sequence).as_deref(), Some(key_id));
}

#[rstest]
#[case::plus(b"\x1b[61:43;2u", "+", "shift+=")]
#[case::ctrl_plus(b"\x1b[61:43;6u", "ctrl++", "ctrl+shift+=")]
#[case::ctrl_question_mark_with_caps_lock(b"\x1b[47:63;70u", "ctrl+?", "ctrl+shift+/")]
#[case::alt_greater_than_repeated(b"\x1b[46:62;4:2u", "alt+>", "shift+alt+.")]
#[case::ctrl_slash_on_an_azerty_layout(b"\x1b[58:47:46;6u", "ctrl+/", "ctrl+shift+:")]
#[case::ctrl_1_on_an_azerty_layout(b"\x1b[38:49:49;6u", "ctrl+1", "ctrl+shift+&")]
#[case::ctrl_plus_in_the_modify_other_keys_format(b"\x1b[27;6;43~", "ctrl++", "ctrl+shift++")]
#[case::question_mark_in_the_modify_other_keys_format(b"\x1b[27;2;63~", "?", "shift+?")]
#[case::ctrl_double_quote(b"\x1b[39:34;6u", "ctrl+\"", "ctrl+shift+'")]
#[case::ctrl_double_quote_in_the_modify_other_keys_format(
    b"\x1b[27;6;34~",
    "ctrl+\"",
    "ctrl+shift+\""
)]
fn testShiftedSymbolIsNamedByTheSymbol(
    #[case] sequence: &[u8],
    #[case] key_id: &str,
    #[case] physical_key_id: &str,
) {
    let parser = KeyParser::new();
    assert_eq!(key_of(&parser, sequence).as_deref(), Some(key_id));
    assert!(parser.matches(sequence, key_id));
    assert!(parser.matches(sequence, physical_key_id));
}

#[test]
fn testShiftedSymbolKeepsTheOtherModifiers() {
    let parser = KeyParser::new();
    assert!(!parser.matches(b"\x1b[61:43;6u", "+"));
    assert!(!parser.matches(b"\x1b[61:43;6u", "ctrl+="));
    assert!(!parser.matches(b"\x1b[61:43;6u", "alt++"));
    assert!(!parser.matches(b"\x1b[61:43;6:3u", "ctrl++"));
    assert!(!parser.matches(b"\x1b[61:43;5u", "ctrl++"));
    assert!(!parser.matches(b"\x1b[61:43;10u", "+"));

    assert_eq!(
        key_of(&parser, b"\x1b[107:75;6u").as_deref(),
        Some("shift+ctrl+k")
    );
    assert!(!parser.matches(b"\x1b[107:75;6u", "ctrl+k"));

    // Not a symbol that Shift types on its own: the terminal may have reported the unshifted key
    assert_eq!(
        key_of(&parser, b"\x1b[27;6;61~").as_deref(),
        Some("shift+ctrl+=")
    );
    assert!(!parser.matches(b"\x1b[27;6;61~", "ctrl+="));
}

#[test]
fn testModifyOtherKeysEnterDoesNotMatchAnotherModifier() {
    let parser = KeyParser::new();
    assert!(!parser.matches(b"\x1b[27;5;13~", "shift+enter"));
    assert!(!parser.matches(b"\x1b[27;5;9~", "ctrl+enter"));
}

#[rstest]
#[case::ctrl_f1(b"\x1b[1;5P", "ctrl+f1")]
#[case::shift_f2(b"\x1b[1;2Q", "shift+f2")]
#[case::shift_ctrl_f4(b"\x1b[1;6S", "shift+ctrl+f4")]
#[case::ctrl_f3_csi(b"\x1b[13;5~", "ctrl+f3")]
#[case::ctrl_f5(b"\x1b[15;5~", "ctrl+f5")]
#[case::shift_f6(b"\x1b[17;2~", "shift+f6")]
#[case::alt_f12(b"\x1b[24;3~", "alt+f12")]
#[case::ctrl_left(b"\x1b[1;5D", "ctrl+left")]
#[case::shift_home(b"\x1b[1;2H", "shift+home")]
#[case::ctrl_delete(b"\x1b[3;5~", "ctrl+delete")]
#[case::ctrl_f1_repeat(b"\x1b[1;5:2P", "ctrl+f1")]
#[case::f5_repeat(b"\x1b[15;1:2~", "f5")]
#[case::ctrl_f1_with_caps_lock(b"\x1b[1;69P", "ctrl+f1")]
#[case::f5_with_num_lock(b"\x1b[15;129~", "f5")]
fn testParseModifiedFunctionKey(#[case] sequence: &[u8], #[case] key_id: &str) {
    let parser = KeyParser::new();
    assert_eq!(key_of(&parser, sequence).as_deref(), Some(key_id));
    assert!(parser.matches(sequence, key_id));

    parser.set_kitty_protocol_active(true);

    assert_eq!(key_of(&parser, sequence).as_deref(), Some(key_id));
    assert!(parser.matches(sequence, key_id));
}

#[test]
fn testParseUnmodifiedFunctionKey() {
    let parser = KeyParser::new();
    assert_eq!(key_of(&parser, b"\x1b[11~").as_deref(), Some("f1"));
    assert_eq!(key_of(&parser, b"\x1b[24~").as_deref(), Some("f12"));

    parser.set_kitty_protocol_active(true);

    assert_eq!(key_of(&parser, b"\x1b[11~").as_deref(), Some("f1"));
    assert_eq!(key_of(&parser, b"\x1b[24~").as_deref(), Some("f12"));
}

#[test]
fn testModifiedFunctionKeyRelease() {
    let parser = kitty();

    assert!(parser.is_key_release(b"\x1b[1;5:3P"));
    assert!(parser.is_key_repeat(b"\x1b[1;5:2P"));
    assert_eq!(
        parser.parse(b"\x1b[1;5:3P").map(|parsed| parsed.event_type),
        Some(KeyEventType::Release)
    );
    assert_eq!(
        parser
            .parse(b"\x1b[15;5:3~")
            .map(|parsed| parsed.event_type),
        Some(KeyEventType::Release)
    );
    assert!(!parser.matches(b"\x1b[1;5:3P", "ctrl+f1"));
    assert!(!parser.is_key_release(b"foo:3P"));
    assert!(!parser.is_key_repeat(b"foo:2S"));
}

#[rstest]
#[case::f1_legacy(false, b"\x1b[P", "f1")]
#[case::f2_legacy(false, b"\x1b[Q", "f2")]
#[case::f3_legacy(false, b"\x1b[13~", "f3")]
#[case::f3_ss3_legacy(false, b"\x1bOR", "f3")]
#[case::f4_legacy(false, b"\x1b[S", "f4")]
#[case::shift_f4_legacy(false, b"\x1b[1;2S", "shift+f4")]
#[case::shift_f10_legacy(false, b"\x1b[21;2~", "shift+f10")]
#[case::f1_kitty(true, b"\x1b[P", "f1")]
#[case::f2_kitty(true, b"\x1b[Q", "f2")]
#[case::f3_kitty(true, b"\x1b[13~", "f3")]
#[case::f3_ss3_kitty(true, b"\x1bOR", "f3")]
#[case::f4_kitty(true, b"\x1b[S", "f4")]
#[case::shift_f4_kitty(true, b"\x1b[1;2S", "shift+f4")]
#[case::shift_f10_kitty(true, b"\x1b[21;2~", "shift+f10")]
fn testCsiFunctionKey(
    #[case] kitty_protocol_active: bool,
    #[case] sequence: &[u8],
    #[case] key_id: &str,
) {
    let parser = KeyParser::new();
    parser.set_kitty_protocol_active(kitty_protocol_active);

    assert_eq!(key_of(&parser, sequence).as_deref(), Some(key_id));
    assert!(parser.matches(sequence, key_id));
}

#[test]
fn testModifiedCsiFunctionKeyDoesNotMatchTheUnmodifiedKey() {
    let parser = KeyParser::new();
    assert!(!parser.matches(b"\x1b[1;5P", "f1"));

    parser.set_kitty_protocol_active(true);

    assert!(!parser.matches(b"\x1b[1;5P", "f1"));
    assert!(parser.is_key_release(b"\x1b[1;1:3P"));
    assert!(parser.is_key_repeat(b"\x1b[1;1:2S"));
}

#[test]
fn testCursorPositionReportIsNotF3WithTheKittyProtocol() {
    let parser = kitty();

    assert_eq!(parser.parse(b"\x1b[1;5R"), None);
    assert!(!parser.matches(b"\x1b[1;5R", "ctrl+f3"));
    assert_eq!(parser.parse(b"\x1b[1;3R"), None);

    // Legacy terminals like xterm report a modified F3 that way
    parser.set_kitty_protocol_active(false);

    assert_eq!(key_of(&parser, b"\x1b[1;5R").as_deref(), Some("ctrl+f3"));
    assert!(parser.matches(b"\x1b[1;5R", "ctrl+f3"));
    assert_eq!(key_of(&parser, b"\x1b[1;3R").as_deref(), Some("alt+f3"));
    assert!(parser.matches(b"\x1b[1;3R", "alt+f3"));
}

#[test]
fn testFunctionKeyWithUnnameableModifierIsNotReported() {
    let parser = KeyParser::new();
    // Modifier value 257 means bit 256 is set, which has no key id.
    assert_eq!(parser.parse(b"\x1b[1;257P"), None);
    assert_eq!(parser.parse(b"\x1b[15;257~"), None);
}

#[test]
fn testModifyOtherKeysIsNotParsedAsAFunctionKey() {
    assert_eq!(
        key_of(&KeyParser::new(), b"\x1b[27;5;13~").as_deref(),
        Some("ctrl+enter")
    );
}
