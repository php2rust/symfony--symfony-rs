//! ClassParserTest.php at symfony/css-selector v8.1.14, on upstream's
//! provider rows.
//!
//! Upstream: symfony/css-selector Tests/Parser/Shortcut/ClassParserTest.php

use symfony_css_selector::parser::shortcut::ClassParser;

use super::common::provider;

#[test]
fn testParse() {
    super::shortcut_parse(
        &ClassParser,
        &provider("Parser/Shortcut/ClassParserTest", "testParse"),
    );
}
