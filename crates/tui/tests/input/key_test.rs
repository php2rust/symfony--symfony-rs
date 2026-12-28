//! Upstream: symfony/tui Tests/Input/KeyTest.php

use php2rs_rustfony_tui::input::key;
use rstest::rstest;

#[rstest]
#[case("Esc", key::ESCAPE)]
#[case("↵", key::ENTER)]
#[case("▲", key::UP)]
#[case("⇟", key::PAGE_DOWN)]
#[case("F6", key::F6)]
#[case("Ctrl+C", &key::ctrl("c"))]
#[case("Ctrl+Shift+X", &key::ctrl_shift("x"))]
#[case("Ctrl+Space", &key::ctrl(key::SPACE))]
#[case("Alt+⇞", &key::alt(key::PAGE_UP))]
#[case("Super+C", &key::super_("c"))]
#[case("Shift+Super+Z", "shift+super+z")]
#[case("?", "?")]
fn testLabel(#[case] expected: &str, #[case] key: &str) {
    assert_eq!(expected, key::label(key));
}
