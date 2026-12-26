//! `MarkdownDescriptorTest`.
//!
//! Upstream: symfony/console Tests/Descriptor/MarkdownDescriptorTest.php

use php2rs_rustfony_console::descriptor::markdown_descriptor::MarkdownDescriptor;

use super::{
    application_objects, assert_application_descriptions, assert_descriptions,
    assert_hidden_options, assert_zero_shortcut, command_objects, input_argument_objects,
    input_definition_objects, input_option_objects,
};

const FORMAT: &str = "md";

#[test]
fn testDescribeInputArgument() {
    assert_descriptions::<MarkdownDescriptor>(FORMAT, input_argument_objects());
}

#[test]
fn testDescribeInputOption() {
    assert_descriptions::<MarkdownDescriptor>(FORMAT, input_option_objects());
}

#[test]
fn testDescribeInputDefinition() {
    assert_descriptions::<MarkdownDescriptor>(FORMAT, input_definition_objects());
}

#[test]
fn testDescribeCommand() {
    assert_descriptions::<MarkdownDescriptor>(FORMAT, command_objects(true));
}

#[test]
fn testDescribeCommandWithHiddenOptions() {
    assert_hidden_options::<MarkdownDescriptor>(FORMAT);
}

#[test]
fn testDescribeApplication() {
    assert_application_descriptions::<MarkdownDescriptor>(FORMAT, application_objects(true));
}

#[test]
fn testDescribeInputOptionWithZeroShortcut() {
    assert_zero_shortcut::<MarkdownDescriptor>();
}
