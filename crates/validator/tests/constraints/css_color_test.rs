//! Port of CssColorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/CssColorTest.php

use php2rs_rustfony_validator::constraints::Names;
use php2rs_rustfony_validator::constraints::css_color::{CssColor, CssColorOptions};
use php2rs_rustfony_validator::exception::Error;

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

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("CssColorDummy");

    let a: CssColor = property_constraint(&metadata, "a");
    assert_eq!(
        a.formats.as_slice(),
        [CssColor::HEX_LONG, CssColor::HEX_SHORT]
    );

    let b: CssColor = property_constraint(&metadata, "b");
    assert_eq!(b.formats.as_slice(), [CssColor::HEX_LONG]);
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("CssColorDummy"));

    let c: CssColor = property_constraint(&metadata, "c");
    assert_eq!(c.formats.as_slice(), [CssColor::HEX_SHORT]);
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
