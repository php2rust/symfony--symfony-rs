//! ElementParserTest.php at symfony/css-selector v8.1.14, on upstream's
//! provider rows.
//!
//! Upstream: symfony/css-selector Tests/Parser/Shortcut/ElementParserTest.php

use php2rs_rustfony_css_selector::parser::shortcut::ElementParser;

use super::common::provider;

#[test]
fn testParse() {
    super::shortcut_parse(
        &ElementParser,
        &provider("Parser/Shortcut/ElementParserTest", "testParse"),
    );
}
