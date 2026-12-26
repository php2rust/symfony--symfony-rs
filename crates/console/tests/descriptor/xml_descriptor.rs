//! `XmlDescriptorTest`.
//!
//! Upstream: symfony/console Tests/Descriptor/XmlDescriptorTest.php

use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::descriptor::descriptor::DescribeOptions;
use php2rs_rustfony_console::descriptor::xml_descriptor::XmlDescriptor;

use super::{
    application_objects, assert_application_descriptions, assert_descriptions,
    assert_hidden_options, assert_zero_shortcut, command_objects, input_argument_objects,
    input_definition_objects, input_option_objects,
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
fn testDescribeCommandWithHiddenOptions() {
    assert_hidden_options::<XmlDescriptor>(FORMAT);
}

#[test]
fn testDescribeApplication() {
    assert_application_descriptions::<XmlDescriptor>(FORMAT, application_objects(false));
}

#[test]
fn testDescribeInputOptionWithZeroShortcut() {
    assert_zero_shortcut::<XmlDescriptor>();
}

#[test]
fn testDescribeCommandWithAmpersandsInUsages() -> Result<(), ConsoleError> {
    let mut command = Command::new(Some("foo"), None)?;
    command
        .set_aliases(["foo&bar"])?
        .add_usage("--filter=\"a&b\"");

    let full =
        XmlDescriptor::get_command_document(&mut command, &DescribeOptions::default())?.save_xml();
    assert!(
        full.contains("<usage>foo --filter=\"a&amp;b\"</usage>"),
        "{full}"
    );
    let short = XmlDescriptor::get_command_document(
        &mut command,
        &DescribeOptions {
            short: true,
            ..DescribeOptions::default()
        },
    )?
    .save_xml();
    assert!(short.contains("<usage>foo&amp;bar</usage>"), "{short}");
    Ok(())
}
