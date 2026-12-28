//! Port of JsonDescriptorTest.php: the tests of
//! AbstractDescriptorTestCase.php with the `JsonDescriptor`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Console/Descriptor/JsonDescriptorTest.php

use php2rs_compatibility_tools::value::{Key, PhpString, Value, json};
use php2rs_rustfony_form::console::descriptor::JsonDescriptor;
use symfony_options_resolver::OptionsResolver;

use super::abstract_descriptor_test_case::{
    Format, describe_option, test_describe_defaults, test_describe_option,
    test_describe_resolved_form_type,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn testDescribeDefaults() -> TestResult {
    test_describe_defaults(&mut JsonDescriptor, Format::Json)
}

#[test]
fn testDescribeResolvedFormType() -> TestResult {
    test_describe_resolved_form_type(&mut JsonDescriptor, Format::Json)
}

#[test]
fn testDescribeOption() -> TestResult {
    test_describe_option(&mut JsonDescriptor, Format::Json)
}

/// The JSON of the option `my_option` with the default `default`.
fn describe_my_option(
    default: Value,
    info: Option<&str>,
    decorated: bool,
) -> Result<Value, Box<dyn std::error::Error>> {
    let resolver = OptionsResolver::new();
    resolver.set_default("my_option", default)?;
    if let Some(info) = info {
        resolver.set_info("my_option", info)?;
    }
    let json = describe_option(&mut JsonDescriptor, resolver, "my_option", decorated)?;
    Ok(json::decode_assoc(json.as_bytes(), 512, false)?)
}

#[test]
fn testDescribeOptionWithMarkupAndDecoratedOutput() -> TestResult {
    let info = "Use <info>format</info>";
    let default = "value<comment>end</comment>";
    let data = describe_my_option(Value::from(default), Some(info), true)?;

    assert_eq!(Some(&Value::from(info)), get(&data, "info"));
    assert_eq!(Some(&Value::from(default)), get(&data, "default"));
    Ok(())
}

#[test]
fn testDescribeOptionWithInvalidUtf8() -> TestResult {
    let data = describe_my_option(Value::from(PhpString::from(&b"bad\xFF"[..])), None, false)?;

    assert_eq!(Some(&Value::from("bad\u{FFFD}")), get(&data, "default"));
    Ok(())
}

/// `$data[$key]`.
fn get<'a>(data: &'a Value, key: &str) -> Option<&'a Value> {
    data.as_array().and_then(|data| data.get(&Key::from(key)))
}
