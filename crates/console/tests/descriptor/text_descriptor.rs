//! `TextDescriptorTest`.
//!
//! Upstream: symfony/console Tests/Descriptor/TextDescriptorTest.php

#![allow(clippy::unwrap_used, reason = "a panic is a test failure")]

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::descriptor::descriptor::{
    Describable, DescribeOptions, DescriptorInterface,
};
use php2rs_rustfony_console::descriptor::text_descriptor::TextDescriptor;
use php2rs_rustfony_console::env::set_server;
use php2rs_rustfony_console::formatter::output_formatter::OutputFormatter;
use php2rs_rustfony_console::helper::helper::Helper;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input_argument::{self, InputArgument};
use php2rs_rustfony_console::input::input_option::{
    InputOption, Shortcut, VALUE_IS_ARRAY, VALUE_NONE, VALUE_REQUIRED,
};
use php2rs_rustfony_console::output::output::{BufferedOutput, VERBOSITY_NORMAL};
use rstest::rstest;

use super::{
    Object, application_objects, assert_application_descriptions, assert_descriptions,
    assert_hidden_options, assert_zero_shortcut, command_objects, describe,
    descriptor_application2, fixture, input_argument_objects, input_definition_objects,
    input_option_objects, normalize_output,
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
fn testDescribeCommandWithHiddenOptions() {
    assert_hidden_options::<TextDescriptor>(FORMAT);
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

/// The text without its formatter tags: `strip_tags($output)` and
/// `Helper::removeDecoration(new OutputFormatter(), $line)`.
fn plain(output: &str) -> String {
    Helper::remove_decoration(&mut OutputFormatter::new(false, vec![]), output).unwrap()
}

/// What the descriptor writes for a terminal of `width` columns, without
/// tags.
fn described(object: Describable<'_>, width: Option<usize>) -> String {
    let mut output = BufferedOutput::new(Some(VERBOSITY_NORMAL), true, None);
    TextDescriptor
        .describe(
            &mut output,
            object,
            &DescribeOptions {
                raw_output: Some(true),
                terminal_width: width,
                ..DescribeOptions::default()
            },
            &mut None,
        )
        .unwrap();
    plain(&output.fetch())
}

fn described_option(option: &InputOption, width: Option<usize>) -> String {
    described(Describable::InputOption(option), width)
}

fn assert_lines_fit(text: &str, width: usize) {
    for line in text.lines() {
        assert!(
            line.len() <= width,
            "Line exceeds terminal width: \"{line}\""
        );
    }
}

#[test]
fn testOptionDescriptionWrapsAtTerminalWidth() {
    let option = InputOption::simple(
        "verbose",
        Some("v"),
        Some(VALUE_NONE),
        "Increase the verbosity of messages: 1 for normal output, 2 for more verbose output and 3 for debug",
    )
    .unwrap();

    let result = described_option(&option, Some(80));

    assert!(result.contains("-v, --verbose"), "{result}");
    assert!(
        result.trim().lines().count() > 1,
        "Long description should wrap to multiple lines"
    );
    assert_lines_fit(result.trim(), 80);
}

#[test]
fn testOptionDescriptionFallbackOnNarrowTerminal() {
    let option = InputOption::simple(
        "update-with-all-dependencies",
        None,
        Some(VALUE_NONE),
        "Allows all inherited dependencies to be updated, including those that are root requirements.",
    )
    .unwrap();

    let result = described_option(&option, Some(50));
    let lines: Vec<&str> = result.trim().lines().collect();

    assert!(
        lines[0].contains("--update-with-all-dependencies"),
        "{result}"
    );
    assert!(
        !lines[0].contains("Allows"),
        "Description should be on the next line when terminal is narrow"
    );
    assert!(lines[1].contains("Allows"), "{result}");
    assert_lines_fit(result.trim(), 50);
}

#[test]
fn testOptionDescriptionWithDefaultWraps() {
    let option = option_with_default(
        "format",
        Shortcut::One("f"),
        "The output format for this very long description that should wrap",
        "txt",
    );

    let result = described_option(&option, Some(60));

    assert_lines_fit(result.trim(), 60);
    assert!(result.contains("[default: \"txt\"]"), "{result}");
}

fn option_with_default(
    name: &str,
    shortcut: Shortcut<'_>,
    description: &str,
    default: &str,
) -> InputOption {
    InputOption::new(
        name,
        shortcut,
        Some(VALUE_REQUIRED),
        description,
        Value::from(default),
        SuggestedValues::None,
    )
    .unwrap()
}

#[test]
fn testHelpTextWrapsAtTerminalWidth() {
    set_server("PHP_SELF", Some("vendor/bin/phpunit"));
    let mut command = Command::new(Some("test:wrap"), None).unwrap();
    command.set_description("Test command");
    command.set_help("This is a very long help text that should be automatically wrapped when the terminal width is not wide enough to display it on a single line.");

    let result = described(Describable::Command(&mut command), Some(60));

    let (_, help) = result.split_once("Help:\n").expect("the help section");
    assert_lines_fit(help.trim(), 60);
}

#[test]
fn testCommandListDescriptionWraps() {
    set_server("PHP_SELF", Some("vendor/bin/phpunit"));
    let mut application = descriptor_application2();
    application.find("completion").unwrap().lock().set_help("");

    let result = described(Describable::Application(&mut application), Some(60));

    assert_lines_fit(&result, 60);
}

#[test]
fn testNoWrappingWhenContentFits() {
    let option =
        InputOption::simple("quiet", Some("q"), Some(VALUE_NONE), "Suppress output").unwrap();

    let result = described_option(&option, Some(80));

    assert!(!result.trim().contains('\n'), "{result}");
}

#[test]
fn testWrappingMeasuresVisibleWidthNotBytes() {
    let option = InputOption::simple(
        "name",
        None,
        Some(VALUE_REQUIRED),
        "Précède les caractères accentués événement téléphone préférée",
    )
    .unwrap();

    let result = described_option(&option, Some(60));
    let lines: Vec<&str> = result.trim_end().lines().collect();

    for line in &lines {
        assert!(Helper::width(line) <= 60, "{line}");
    }
    // wrapping on bytes would count the accents twice and break one word earlier
    assert!(lines[0].ends_with("accentués"), "{result}");
}

#[test]
fn testWrappingDoesNotCountFormatterTags() {
    let option = option_with_default(
        "flag",
        Shortcut::None,
        "Chooses the mode used for processing",
        "super-long-default-value",
    );

    let result = described_option(&option, Some(60));
    let lines: Vec<&str> = result.trim_end().lines().collect();

    assert!(lines[0].ends_with("processing"), "{result}");
    assert!(
        lines[1].contains("[default: \"super-long-default-value\"]"),
        "{result}"
    );
}

#[test]
fn testWrappingOnWideTerminal() {
    let option = InputOption::simple(
        "name",
        None,
        Some(VALUE_REQUIRED),
        &"long description ".repeat(30),
    )
    .unwrap();

    let result = described_option(&option, Some(200));
    let lines: Vec<&str> = result.trim_end().lines().collect();

    assert_eq!(3, lines.len(), "{result}");
    assert!(lines[0].contains("long description"), "{result}");
    for line in lines {
        assert!(Helper::width(line) <= 200, "{line}");
    }
}

#[test]
fn testUnboundedOutputWhenNotATty() {
    let option = InputOption::simple(
        "name",
        None,
        Some(VALUE_REQUIRED),
        &"long description ".repeat(30),
    )
    .unwrap();

    let result = described_option(&option, None);

    assert_eq!(1, result.trim_end().lines().count(), "{result}");
}

#[rstest]
#[case::trailing_backslash("App\\Entity\\".into(), r#""App\Entity\""#)]
#[case::several_trailing_backslashes("\\\\".into(), r#""\\""#)]
#[case::trailing_backslashes_in_an_array(
    Value::Array(PhpArray::list(["App\\Entity\\", "C:\\"].map(Value::from))),
    r#"["App\Entity\","C:\"]"#
)]
#[case::style_tag_and_trailing_backslash("<info>\\".into(), r#""<info>\""#)]
#[case::backslash_before_a_style_tag("foo\\<info>".into(), r#""foo\<info>""#)]
fn testDescribeDefaultValueWithSpecialCharacters(
    #[case] default: Value,
    #[case] expected_default: &str,
) {
    let mode = match &default {
        Value::Array(_) => VALUE_IS_ARRAY | VALUE_REQUIRED,
        _ => VALUE_REQUIRED,
    };
    let option = InputOption::new(
        "option_name",
        Shortcut::None,
        Some(mode),
        "",
        default,
        SuggestedValues::None,
    )
    .unwrap();

    let mut output = BufferedOutput::new(None, false, None);
    TextDescriptor
        .describe(
            &mut output,
            Describable::InputOption(&option),
            &DescribeOptions::default(),
            &mut None,
        )
        .unwrap();

    let description = output.fetch();
    assert!(
        description.contains(&format!("[default: {expected_default}]")),
        "{description}"
    );
}
