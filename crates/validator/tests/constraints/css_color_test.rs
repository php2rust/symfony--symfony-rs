//! Port of CssColorTest.php. testAttributes waits for the `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/CssColorTest.php

use symfony_validator::constraints::Names;
use symfony_validator::constraints::css_color::{CssColor, CssColorOptions};
use symfony_validator::exception::Error;

#[test]
fn testMissingPatternDoctrineStyle() -> Result<(), Error> {
    let constraint = CssColor::new(CssColorOptions {
        formats: Some(Names::Many(Vec::new())),
        ..CssColorOptions::default()
    })?;

    assert_eq!(
        constraint.formats.as_slice(),
        [
            CssColor::HEX_LONG,
            CssColor::HEX_LONG_WITH_ALPHA,
            CssColor::HEX_SHORT,
            CssColor::HEX_SHORT_WITH_ALPHA,
            CssColor::BASIC_NAMED_COLORS,
            CssColor::EXTENDED_NAMED_COLORS,
            CssColor::SYSTEM_COLORS,
            CssColor::KEYWORDS,
            CssColor::RGB,
            CssColor::RGBA,
            CssColor::HSL,
            CssColor::HSLA,
        ]
    );
    Ok(())
}
