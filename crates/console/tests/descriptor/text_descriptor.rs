//! `TextDescriptorTest`.
//!
//! Upstream: symfony/console Tests/Descriptor/TextDescriptorTest.php

#![allow(clippy::unwrap_used, reason = "a panic is a test failure")]

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_console::descriptor::descriptor::{
    Describable, DescribeOptions, DescriptorInterface,
};
use php2rs_rustfony_console::descriptor::text_descriptor::TextDescriptor;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input_argument::{self, InputArgument};
use php2rs_rustfony_console::output::output::BufferedOutput;

use super::{
    Object, application_objects, assert_application_descriptions, assert_descriptions,
    assert_zero_shortcut, command_objects, describe, descriptor_application2, fixture,
    input_argument_objects, input_definition_objects, input_option_objects, normalize_output,
};

const FORMAT: &str = "txt";

#[test]
fn testDescribeInputArgument() {
    assert_descriptions::<TextDescriptor>(FORMAT, input_argument_objects());
}

#[test]
fn testDescribeInputOption() {
    assert_descriptions::<TextDescriptor>(FORMAT, input_option_objects());
}

#[test]
fn testDescribeInputDefinition() {
    assert_descriptions::<TextDescriptor>(FORMAT, input_definition_objects());
}

#[test]
fn testDescribeCommand() {
    assert_descriptions::<TextDescriptor>(FORMAT, command_objects(true));
}

#[test]
fn testDescribeApplication() {
    assert_application_descriptions::<TextDescriptor>(FORMAT, application_objects(true));
}

#[test]
fn testDescribeInputArgumentWithMultibyteName() {
    let mut output = BufferedOutput::new(None, false, None);
    let argument = InputArgument::new(
        "路径",
        Some(input_argument::REQUIRED),
        "",
        Value::Null,
        SuggestedValues::None,
    )
    .unwrap();
    TextDescriptor
        .describe(
            &mut output,
            Describable::InputArgument(&argument),
            &DescribeOptions {
                raw_output: Some(true),
                ..DescribeOptions::default()
            },
            &mut None,
        )
        .unwrap();

    assert!(output.fetch().contains("路径"));
}

#[test]
fn testDescribeApplicationWithFilteredNamespace() {
    let application = descriptor_application2();

    let expected = fixture("application_filtered_namespace.txt");
    let actual = describe(
        &mut TextDescriptor,
        &mut Object::Application(application),
        DescribeOptions {
            namespace: Some("command4".to_owned()),
            ..DescribeOptions::default()
        },
    );
    assert_eq!(normalize_output(&expected), normalize_output(&actual));
}

#[test]
fn testDescribeInputOptionWithZeroShortcut() {
    assert_zero_shortcut::<TextDescriptor>();
}
