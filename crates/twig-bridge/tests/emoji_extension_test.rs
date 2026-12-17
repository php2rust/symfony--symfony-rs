//! Port of EmojiExtensionTest.php (feature `emoji`).
//!
//! Upstream: symfony/twig-bridge Tests/Extension/EmojiExtensionTest.php

use rstest::rstest;
use symfony_twig_bridge::extension::EmojiExtension;

#[rstest]
#[case::text("🅰️", ":a:", None)]
#[case::slack("🅰️", ":a:", Some("slack"))]
#[case::github("🅰", ":a:", Some("github"))]
fn testEmojify(#[case] expected: &str, #[case] string: &str, #[case] catalog: Option<&str>) {
    let extension = EmojiExtension::new(None).unwrap();
    assert_eq!(expected, extension.emojify(string, catalog).unwrap());
}
