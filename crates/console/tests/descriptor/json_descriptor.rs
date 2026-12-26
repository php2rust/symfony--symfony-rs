//! `JsonDescriptorTest`: the output and the fixture are compared decoded
//! (`json_decode($output, true)`), their strings normalized, with PHP's
//! `==`.
//!
//! Upstream: symfony/console Tests/Descriptor/JsonDescriptorTest.php

#![allow(clippy::expect_used, reason = "a panic is a test failure")]

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::descriptor::descriptor::DescribeOptions;
use php2rs_rustfony_console::descriptor::json_descriptor::JsonDescriptor;

use super::{
    Object, application_objects, assert_zero_shortcut, command_objects, describe,
    descriptor_command5, fixture, input_argument_objects, input_definition_objects,
    input_option_objects, normalize_output,
};

const FORMAT: &str = "json";

/// `normalizeOutputRecursively($output)`.
fn normalize_output_recursively(value: &Value) -> Value {
    match value {
        Value::Array(array) => {
            let mut normalized = PhpArray::new();
            for (key, value) in array {
                normalized.insert(key.clone(), normalize_output_recursively(value));
            }
            normalized.into()
        }
        Value::Null | Value::Bool(_) => value.clone(),
        other => {
            let string = other
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            normalize_output(&string).into()
        }
    }
}

/// `normalizeOutput($output)`.
fn normalize(output: &str) -> Value {
    let decoded = decode_assoc(output.as_bytes(), 512, false).expect("valid JSON");
    normalize_output_recursively(&decoded)
}

fn assert_descriptions(objects: Vec<(&'static str, Object)>, applications: bool) {
    for (name, mut object) in objects {
        if let Object::Application(application) = &mut object
            && applications
        {
            // the "completion" command has dynamic help information depending on the shell
            application
                .find("completion")
                .expect("completion")
                .lock()
                .set_help("");
        }
        assert_description(name, &mut object, DescribeOptions::default());
    }
}

fn assert_description(name: &str, object: &mut Object, options: DescribeOptions) {
    let expected = fixture(&format!("{name}.{FORMAT}"));
    let actual = describe(&mut JsonDescriptor, object, options);
    let (expected, actual) = (normalize(&expected), normalize(&actual));
    assert!(
        loose_equals(&expected, &actual),
        "{name}.{FORMAT}: {expected:?} != {actual:?}"
    );
}

#[test]
fn testDescribeInputArgument() {
    assert_descriptions(input_argument_objects(), false);
}

#[test]
fn testDescribeInputOption() {
    assert_descriptions(input_option_objects(), false);
}

#[test]
fn testDescribeInputDefinition() {
    assert_descriptions(input_definition_objects(), false);
}

#[test]
fn testDescribeCommand() {
    assert_descriptions(command_objects(false), false);
}

#[test]
fn testDescribeCommandWithHiddenOptions() {
    assert_description(
        "command_5_with_hidden_options",
        &mut Object::Command(descriptor_command5()),
        DescribeOptions {
            show_hidden_options: true,
            ..DescribeOptions::default()
        },
    );
}

#[test]
fn testDescribeApplication() {
    assert_descriptions(application_objects(false), true);
}

#[test]
fn testDescribeInputOptionWithZeroShortcut() {
    assert_zero_shortcut::<JsonDescriptor>();
}
