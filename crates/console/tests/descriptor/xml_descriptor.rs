//! `XmlDescriptorTest`.
//!
//! Upstream: symfony/console Tests/Descriptor/XmlDescriptorTest.php

use php2rs_rustfony_console::descriptor::xml_descriptor::XmlDescriptor;

use super::{
    application_objects, assert_application_descriptions, assert_descriptions, command_objects,
    input_argument_objects, input_definition_objects, input_option_objects,
};

const FORMAT: &str = "xml";

#[test]
fn testDescribeInputArgument() {
    assert_descriptions::<XmlDescriptor>(FORMAT, input_argument_objects());
}

#[test]
fn testDescribeInputOption() {
    assert_descriptions::<XmlDescriptor>(FORMAT, input_option_objects());
}

#[test]
fn testDescribeInputDefinition() {
    assert_descriptions::<XmlDescriptor>(FORMAT, input_definition_objects());
}

#[test]
fn testDescribeCommand() {
    assert_descriptions::<XmlDescriptor>(FORMAT, command_objects(false));
}

#[test]
fn testDescribeApplication() {
    assert_application_descriptions::<XmlDescriptor>(FORMAT, application_objects(false));
}
