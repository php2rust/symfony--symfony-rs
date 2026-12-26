//! `ReStructuredTextDescriptorTest`.
//!
//! Upstream: symfony/console Tests/Descriptor/ReStructuredTextDescriptorTest.php

use php2rs_rustfony_console::descriptor::re_structured_text_descriptor::ReStructuredTextDescriptor;

use super::{
    application_objects, assert_application_descriptions, assert_descriptions,
    assert_hidden_options, assert_zero_shortcut, command_objects, input_argument_objects,
    input_definition_objects, input_option_objects,
};

const FORMAT: &str = "rst";

#[test]
fn testDescribeInputArgument() {
    assert_descriptions::<ReStructuredTextDescriptor>(FORMAT, input_argument_objects());
}

#[test]
fn testDescribeInputOption() {
    assert_descriptions::<ReStructuredTextDescriptor>(FORMAT, input_option_objects());
}

#[test]
fn testDescribeInputDefinition() {
    assert_descriptions::<ReStructuredTextDescriptor>(FORMAT, input_definition_objects());
}

#[test]
fn testDescribeCommand() {
    assert_descriptions::<ReStructuredTextDescriptor>(FORMAT, command_objects(true));
}

#[test]
fn testDescribeCommandWithHiddenOptions() {
    assert_hidden_options::<ReStructuredTextDescriptor>(FORMAT);
}

#[test]
fn testDescribeApplication() {
    assert_application_descriptions::<ReStructuredTextDescriptor>(
        FORMAT,
        application_objects(true),
    );
}

#[test]
fn testDescribeInputOptionWithZeroShortcut() {
    assert_zero_shortcut::<ReStructuredTextDescriptor>();
}
