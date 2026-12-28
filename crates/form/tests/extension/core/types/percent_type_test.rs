//! Port of Extension/Core/Type/PercentTypeTest.php.
//!
//! `IntlTestHelper::requireFullIntl()` passes and sets the default locale
//! to `en`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/PercentTypeTest.php

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::percent_type;

use super::base_type_test_case::{self as base, assert_identical};
use crate::common::assert_equals;

/// `setUp()`.
fn set_up() {
    Locale::set_default("en");
}

/// `$this->factory->create(self::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    set_up();
    base::factory().create(percent_type::CLASS, Value::Null, options)
}

#[test]
fn testSubmitWithRoundingMode() -> Result<(), Error> {
    let form = create(arr![
        "scale" => 2,
        "rounding_mode" => i64::from(NumberFormatter::ROUND_CEILING),
    ])?;
    form.submit(Value::from("1.23456"), true)?;

    assert_equals(&Value::Float(0.0124), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let (empty_data, expected_data) = (Value::from("10"), Value::Float(0.1));
    let form = create(arr![
        "empty_data" => empty_data.clone(),
        "rounding_mode" => i64::from(NumberFormatter::ROUND_UP),
    ])?;
    form.submit(Value::Null, true)?;

    assert_identical(&empty_data, &form.get_view_data()?);
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

#[test]
fn testHtml5EnablesSpecificFormatting() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_CH");
    let form = base::factory().create(
        percent_type::CLASS,
        Value::Null,
        arr![
            "html5" => true,
            "rounding_mode" => i64::from(NumberFormatter::ROUND_UP),
            "scale" => 2,
            "type" => "integer",
        ],
    )?;
    form.set_data(Value::from("1234.56"))?;

    assert_identical(
        &Value::from("1234.56"),
        &form.create_view(None)?.var("value"),
    );
    assert_identical(&Value::from("number"), &form.create_view(None)?.var("type"));
    Ok(())
}

#[test]
fn testSubmitWithoutRoundingMode() -> Result<(), Error> {
    let form = create(arr!["scale" => 2])?;
    form.submit(Value::from("1.23456"), true)?;

    assert_equals(&Value::Float(0.0123), &form.get_data()?);
    Ok(())
}
