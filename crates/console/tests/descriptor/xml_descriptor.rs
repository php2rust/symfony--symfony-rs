//! `XmlDescriptorTest`.
//!
//! Upstream: symfony/console Tests/Descriptor/XmlDescriptorTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::descriptor::descriptor::DescribeOptions;
use php2rs_rustfony_console::descriptor::xml_descriptor::XmlDescriptor;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input_argument::{InputArgument, OPTIONAL};
use php2rs_rustfony_console::input::input_definition::InputDefinition;
use php2rs_rustfony_console::input::input_option::{InputOption, Shortcut, VALUE_REQUIRED};
use rstest::rstest;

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

#[rstest]
#[case::null(Value::Null, &[])]
#[case::zero(Value::Int(0), &["0"])]
#[case::float_zero(Value::Float(0.0), &["0"])]
#[case::zero_string(Value::from("0"), &["0"])]
#[case::empty_string(Value::from(""), &[""])]
#[case::text_false(Value::Bool(false), &["false"])]
#[case::integer(Value::Int(3), &["3"])]
fn testDescribeDefaultValues(
    #[case] default: Value,
    #[case] expected: &[&str],
) -> Result<(), ConsoleError> {
    let document = XmlDescriptor::get_input_definition_document(
        &InputDefinition::new(vec![
            InputArgument::new(
                "foo",
                Some(OPTIONAL),
                "",
                default.clone(),
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "bar",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "",
                default,
                SuggestedValues::None,
            )?
            .into(),
        ])?,
        &DescribeOptions::default(),
    )
    .save_xml();

    // The two <defaults> elements, with their <default> texts.
    let defaults: Vec<Vec<&str>> = document
        .split("<defaults")
        .skip(1)
        .map(|rest| {
            let end = rest.find("</defaults>").unwrap_or_default();
            rest[..end]
                .split("<default")
                .skip(1)
                .map(|default| {
                    let text = default.split("</default>").next().unwrap_or_default();
                    text.strip_prefix('>').unwrap_or_default()
                })
                .collect()
        })
        .collect();
    assert_eq!(vec![expected.to_vec(); 2], defaults, "{document}");
    Ok(())
}
