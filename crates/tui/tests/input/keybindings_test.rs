//! Upstream: symfony/tui Tests/Input/KeybindingsTest.php

use php2rs_rustfony_tui::Exception;
use php2rs_rustfony_tui::input::{Bindings, Keybindings, key};
use rstest::rstest;

/// `new Keybindings(['action' => $keyIds])`.
fn keybindings(key_ids: &[&str]) -> php2rs_rustfony_tui::Result<Keybindings> {
    let key_ids = key_ids.iter().map(|id| (*id).to_owned()).collect();
    Keybindings::new(Bindings::from_iter([("action".to_owned(), key_ids)]), None)
}

#[rstest]
#[case("c")]
#[case("+")]
#[case("ctrl++")]
#[case(key::ENTER)]
#[case(&key::ctrl("c"))]
#[case(&key::ctrl_shift("k"))]
#[case("CTRL+C")]
#[case("shift+ctrl+alt+super+hyper+meta+a")]
#[case("esc")]
#[case("return")]
#[case("clear")]
#[case("alt+7")]
#[case("ctrl+]")]
#[case("F12")]
fn testValidKeyIdIsAccepted(#[case] key_id: &str) {
    let keybindings = keybindings(&[key_id]).unwrap();

    assert_eq!([key_id], keybindings.get_bindings("action"));
}

#[test]
fn testEveryKeyConstantIsAccepted() {
    let key_ids = [
        key::ESCAPE,
        key::ENTER,
        key::TAB,
        key::SPACE,
        key::BACKSPACE,
        key::DELETE,
        key::INSERT,
        key::HOME,
        key::END,
        key::PAGE_UP,
        key::PAGE_DOWN,
        key::UP,
        key::DOWN,
        key::LEFT,
        key::RIGHT,
        key::F1,
        key::F2,
        key::F3,
        key::F4,
        key::F5,
        key::F6,
        key::F7,
        key::F8,
        key::F9,
        key::F10,
        key::F11,
        key::F12,
    ];
    let keybindings = keybindings(&key_ids).unwrap();

    assert_eq!(key_ids, keybindings.get_bindings("action"));
}

#[rstest]
#[case::typo("escpe", "escpe")]
#[case::typo_behind_a_modifier("ctrl+escpe", "escpe")]
#[case::missing_underscore("pageup", "pageup")]
#[case::no_such_function_key("f13", "f13")]
#[case::keypad_enter("kp_enter", "kp_enter")]
#[case::non_ascii_character("alt+é", "é")]
#[case::space_character("ctrl+ ", " ")]
fn testUnknownKeyNameIsRejected(#[case] key_id: &str, #[case] key: &str) {
    let Err(Exception::InvalidArgument(message)) = keybindings(&["ctrl+c", key_id]) else {
        panic!("expected an InvalidArgumentException");
    };

    assert!(
        message.contains(&format!(
            "Invalid key id \"{key_id}\": \"{key}\" is not a key name"
        )),
        "{message}"
    );
}

#[rstest]
#[case::typo("ctlr+x")]
#[case::macos_name("cmd+c")]
#[case::no_key("ctrl+")]
#[case::empty("")]
fn testInvalidKeyIdIsRejected(#[case] key_id: &str) {
    let Err(Exception::InvalidArgument(message)) = keybindings(&["ctrl+c", key_id]) else {
        panic!("expected an InvalidArgumentException");
    };

    assert!(
        message.contains(&format!(
            "Invalid key id \"{key_id}\": expected a key, optionally preceded by modifiers among \"shift\", \"ctrl\", \"alt\", \"super\", \"hyper\", \"meta\"."
        )),
        "{message}"
    );
}
