//! HashParserTest.php at symfony/css-selector v8.1.14, on upstream's
//! provider rows.
//!
//! Upstream: symfony/css-selector Tests/Parser/Shortcut/HashParserTest.php

use symfony_css_selector::parser::shortcut::HashParser;

use super::common::provider;

#[test]
fn testParse() {
    super::shortcut_parse(
        &HashParser,
        &provider("Parser/Shortcut/HashParserTest", "testParse"),
    );
}
