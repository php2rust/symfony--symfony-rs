//! What upstream's descriptor tests share: `ObjectsProvider`, the fixture
//! commands and applications (`Tests/Fixtures/Descriptor*.php`) and
//! `AbstractDescriptorTestCase::assertDescription()`. Each test class is
//! a file here, with upstream's test names.
//!
//! The fixture files are upstream's, copied to `tests/Fixtures/descriptor`.
//!
//! Upstream: symfony/console Tests/Descriptor/AbstractDescriptorTestCase.php Tests/Descriptor/ObjectsProvider.php Tests/Fixtures/DescriptorApplication1.php Tests/Fixtures/DescriptorApplication2.php Tests/Fixtures/DescriptorApplicationMbString.php Tests/Fixtures/DescriptorCommand1.php Tests/Fixtures/DescriptorCommand2.php Tests/Fixtures/DescriptorCommand3.php Tests/Fixtures/DescriptorCommand4.php Tests/Fixtures/DescriptorCommand5.php Tests/Fixtures/DescriptorCommandMbString.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

mod application_description;
mod json_descriptor;
mod markdown_descriptor;
mod re_structured_text_descriptor;
mod text_descriptor;
mod xml_descriptor;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::application::{Application, SharedCommand};
use php2rs_rustfony_console::command::command::Command;
use php2rs_rustfony_console::descriptor::descriptor::{
    Describable, DescribeOptions, DescriptorInterface,
};
use php2rs_rustfony_console::env::{server, set_server};
use php2rs_rustfony_console::helper::command_invocation::{Invoked, format as invocation};
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input_argument::{self, InputArgument};
use php2rs_rustfony_console::input::input_definition::{InputDefinition, Item};
use php2rs_rustfony_console::input::input_option::{self, InputOption, Shortcut};
use php2rs_rustfony_console::output::output::{BufferedOutput, VERBOSITY_NORMAL};

/// An object `ObjectsProvider` gives.
#[expect(clippy::large_enum_variant, reason = "a few test objects")]
pub enum Object {
    InputArgument(InputArgument),
    InputOption(InputOption),
    InputDefinition(InputDefinition),
    Command(Command),
    Application(Application),
}

impl Object {
    pub fn describable(&mut self) -> Describable<'_> {
        match self {
            Self::InputArgument(argument) => Describable::InputArgument(argument),
            Self::InputOption(option) => Describable::InputOption(option),
            Self::InputDefinition(definition) => Describable::InputDefinition(definition),
            Self::Command(command) => Describable::Command(command),
            Self::Application(application) => Describable::Application(application),
        }
    }
}

fn argument(name: &str, mode: i64, description: &str, default: Value) -> InputArgument {
    InputArgument::new(
        name,
        Some(mode),
        description,
        default,
        SuggestedValues::None,
    )
    .unwrap()
}

fn option(
    name: &str,
    shortcut: Shortcut<'_>,
    mode: i64,
    description: &str,
    default: Value,
) -> InputOption {
    InputOption::new(
        name,
        shortcut,
        Some(mode),
        description,
        default,
        SuggestedValues::None,
    )
    .unwrap()
}

fn strings(values: &[&str]) -> Value {
    PhpArray::list(values.iter().map(|v| Value::from(*v))).into()
}

/// `ObjectsProvider::getInputArguments()`.
pub fn input_arguments() -> Vec<(&'static str, InputArgument)> {
    use input_argument::{IS_ARRAY, OPTIONAL, REQUIRED};
    vec![
        (
            "input_argument_1",
            argument("argument_name", REQUIRED, "", Value::Null),
        ),
        (
            "input_argument_2",
            argument(
                "argument_name",
                IS_ARRAY,
                "argument description",
                Value::Null,
            ),
        ),
        (
            "input_argument_3",
            argument(
                "argument_name",
                OPTIONAL,
                "argument description",
                "default_value".into(),
            ),
        ),
        (
            "input_argument_4",
            argument(
                "argument_name",
                REQUIRED,
                "multiline\nargument description",
                Value::Null,
            ),
        ),
        (
            "input_argument_with_style",
            argument(
                "argument_name",
                OPTIONAL,
                "argument description",
                "<comment>style</>".into(),
            ),
        ),
        (
            "input_argument_with_default_inf_value",
            argument(
                "argument_name",
                OPTIONAL,
                "argument description",
                f64::INFINITY.into(),
            ),
        ),
    ]
}

/// `ObjectsProvider::getInputOptions()`.
#[expect(clippy::too_many_lines, reason = "upstream's list")]
pub fn input_options() -> Vec<(&'static str, InputOption)> {
    use input_option::{
        DEPRECATED, HIDDEN, VALUE_IS_ARRAY, VALUE_NONE, VALUE_OPTIONAL, VALUE_REQUIRED,
    };
    vec![
        (
            "input_option_1",
            option(
                "option_name",
                Shortcut::One("o"),
                VALUE_NONE,
                "",
                Value::Null,
            ),
        ),
        (
            "input_option_2",
            option(
                "option_name",
                Shortcut::One("o"),
                VALUE_OPTIONAL,
                "option description",
                "default_value".into(),
            ),
        ),
        (
            "input_option_3",
            option(
                "option_name",
                Shortcut::One("o"),
                VALUE_REQUIRED,
                "option description",
                Value::Null,
            ),
        ),
        (
            "input_option_4",
            option(
                "option_name",
                Shortcut::One("o"),
                VALUE_IS_ARRAY | VALUE_OPTIONAL,
                "option description",
                strings(&[]),
            ),
        ),
        (
            "input_option_5",
            option(
                "option_name",
                Shortcut::One("o"),
                VALUE_REQUIRED,
                "multiline\noption description",
                Value::Null,
            ),
        ),
        (
            "input_option_6",
            option(
                "option_name",
                Shortcut::Many(&["o", "O"]),
                VALUE_REQUIRED,
                "option with multiple shortcuts",
                Value::Null,
            ),
        ),
        (
            "input_option_deprecated",
            option(
                "option_name",
                Shortcut::One("o"),
                DEPRECATED,
                "deprecated option description",
                Value::Null,
            ),
        ),
        (
            "input_option_hidden",
            option(
                "option_name",
                Shortcut::One("o"),
                HIDDEN,
                "hidden option description",
                Value::Null,
            ),
        ),
        (
            "input_option_with_style",
            option(
                "option_name",
                Shortcut::One("o"),
                VALUE_REQUIRED,
                "option description",
                "<comment>style</>".into(),
            ),
        ),
        (
            "input_option_with_style_array",
            option(
                "option_name",
                Shortcut::One("o"),
                VALUE_IS_ARRAY | VALUE_REQUIRED,
                "option description",
                strings(&["<comment>Hello</comment>", "<info>world</info>"]),
            ),
        ),
        (
            "input_option_with_default_inf_value",
            option(
                "option_name",
                Shortcut::One("o"),
                VALUE_OPTIONAL,
                "option description",
                f64::INFINITY.into(),
            ),
        ),
    ]
}

/// `ObjectsProvider::getInputDefinitions()`.
pub fn input_definitions() -> Vec<(&'static str, InputDefinition)> {
    let argument = || argument("argument_name", input_argument::REQUIRED, "", Value::Null);
    let option = || {
        option(
            "option_name",
            Shortcut::One("o"),
            input_option::VALUE_NONE,
            "",
            Value::Null,
        )
    };
    let definition = |items: Vec<Item>| InputDefinition::new(items).unwrap();
    vec![
        ("input_definition_1", definition(vec![])),
        ("input_definition_2", definition(vec![argument().into()])),
        ("input_definition_3", definition(vec![option().into()])),
        (
            "input_definition_4",
            definition(vec![argument().into(), option().into()]),
        ),
    ]
}

fn command(name: &str) -> Command {
    let mut command = Command::new(None, None).unwrap();
    command.set_name(name).unwrap();
    command
}

/// `DescriptorCommand1`.
pub fn descriptor_command1() -> Command {
    let mut command = command("descriptor:command1");
    command
        .set_aliases(["alias1", "alias2"])
        .unwrap()
        .set_description("command 1 description")
        .set_help("command 1 help");
    command
}

/// `DescriptorCommand2`.
pub fn descriptor_command2() -> Command {
    let mut command = command("descriptor:command2");
    command
        .set_description("command 2 description")
        .set_help("command 2 help")
        .add_usage("-o|--option_name <argument_name>")
        .add_usage("<argument_name>")
        .add_argument(
            "argument_name",
            Some(input_argument::REQUIRED),
            "",
            Value::Null,
            SuggestedValues::None,
        )
        .unwrap()
        .add_option(
            "option_name",
            Shortcut::One("o"),
            Some(input_option::VALUE_NONE),
            "",
            Value::Null,
            SuggestedValues::None,
        )
        .unwrap();
    command
}

/// `DescriptorCommand3`.
pub fn descriptor_command3() -> Command {
    let mut command = command("descriptor:command3");
    command
        .set_description("command 3 description")
        .set_help("command 3 help")
        .set_hidden(true);
    command
}

/// `DescriptorCommand4`.
pub fn descriptor_command4() -> Command {
    let mut command = command("descriptor:command4");
    command
        .set_aliases(["descriptor:alias_command4", "command4:descriptor"])
        .unwrap();
    command
}

/// `DescriptorCommand5`.
pub fn descriptor_command5() -> Command {
    let mut command = command("descriptor:command5");
    command
        .set_description("command 5 description")
        .set_help("command 5 help");
    for (name, shortcut, mode) in [
        ("deprecated_option", "y", input_option::DEPRECATED),
        ("hidden_option", "z", input_option::HIDDEN),
    ] {
        command
            .add_option(
                name,
                Shortcut::One(shortcut),
                Some(mode),
                "",
                Value::Null,
                SuggestedValues::None,
            )
            .unwrap();
    }
    command
}

/// `DescriptorCommandMbString`.
pub fn descriptor_command_mb_string() -> Command {
    let mut command = command("descriptor:åèä");
    command
        .set_description("command åèä description")
        .set_help("command åèä help")
        .add_usage("-o|--option_name <argument_name>")
        .add_usage("<argument_name>")
        .add_argument(
            "argument_åèä",
            Some(input_argument::REQUIRED),
            "",
            Value::Null,
            SuggestedValues::None,
        )
        .unwrap()
        .add_option(
            "option_åèä",
            Shortcut::One("o"),
            Some(input_option::VALUE_NONE),
            "",
            Value::Null,
            SuggestedValues::None,
        )
        .unwrap();
    command
}

/// `ObjectsProvider::getCommands()`.
pub fn commands() -> Vec<(&'static str, Command)> {
    vec![
        ("command_1", descriptor_command1()),
        ("command_2", descriptor_command2()),
        ("command_5", descriptor_command5()),
    ]
}

/// `DescriptorApplication1`.
pub fn descriptor_application1() -> Application {
    Application::default()
}

/// `DescriptorApplication2`.
pub fn descriptor_application2() -> Application {
    let mut application = Application::new("My Symfony application", "v1.0");
    for command in [
        descriptor_command1(),
        descriptor_command2(),
        descriptor_command3(),
        descriptor_command4(),
        descriptor_command5(),
    ] {
        application
            .add_command(SharedCommand::new(command))
            .unwrap();
    }
    application
}

/// `DescriptorApplicationMbString`.
pub fn descriptor_application_mb_string() -> Application {
    let mut application = Application::new("MbString åpplicätion", "UNKNOWN");
    application
        .add_command(SharedCommand::new(descriptor_command_mb_string()))
        .unwrap();
    application
}

/// `ObjectsProvider::getApplications()`.
pub fn applications() -> Vec<(&'static str, Application)> {
    vec![
        ("application_1", descriptor_application1()),
        ("application_2", descriptor_application2()),
    ]
}

/// `getDescribe*TestData()`: the objects with their names.
pub fn input_argument_objects() -> Vec<(&'static str, Object)> {
    input_arguments()
        .into_iter()
        .map(|(name, o)| (name, Object::InputArgument(o)))
        .collect()
}

pub fn input_option_objects() -> Vec<(&'static str, Object)> {
    input_options()
        .into_iter()
        .map(|(name, o)| (name, Object::InputOption(o)))
        .collect()
}

pub fn input_definition_objects() -> Vec<(&'static str, Object)> {
    input_definitions()
        .into_iter()
        .map(|(name, o)| (name, Object::InputDefinition(o)))
        .collect()
}

/// `getDescribeCommandTestData()`, with `command_mbstring` for the
/// formats that add it.
pub fn command_objects(mb_string: bool) -> Vec<(&'static str, Object)> {
    let mut objects: Vec<(&str, Object)> = commands()
        .into_iter()
        .map(|(name, o)| (name, Object::Command(o)))
        .collect();
    if mb_string {
        objects.push((
            "command_mbstring",
            Object::Command(descriptor_command_mb_string()),
        ));
    }
    objects
}

/// `getDescribeApplicationTestData()`, with `application_mbstring` for
/// the formats that add it.
pub fn application_objects(mb_string: bool) -> Vec<(&'static str, Object)> {
    let mut objects: Vec<(&str, Object)> = applications()
        .into_iter()
        .map(|(name, o)| (name, Object::Application(o)))
        .collect();
    if mb_string {
        objects.push((
            "application_mbstring",
            Object::Application(descriptor_application_mb_string()),
        ));
    }
    objects
}

/// `file_get_contents(__DIR__."/../Fixtures/$name.$format")`.
pub fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/Fixtures/descriptor/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// `normalizeOutput($output)`.
pub fn normalize_output(output: &str) -> String {
    let php_self = server("PHP_SELF").unwrap_or_default();
    let command_name = php_self.rsplit('/').next().unwrap_or_default().to_owned();
    output
        .replace(&invocation(Invoked::Launcher, None), "%%PHP_SELF%%")
        .replace("%%PHP_SELF%%", &php_self)
        .replace("%%PHP_SELF_FULL%%", &php_self)
        .replace("%%COMMAND_NAME%%", &command_name)
        .replace("%%SHELL%%", "")
        .trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
        .to_owned()
}

/// What the descriptor writes for the object (`assertDescription()`'s
/// buffer), with `raw_output` set.
pub fn describe(
    descriptor: &mut dyn DescriptorInterface,
    object: &mut Object,
    options: DescribeOptions,
) -> String {
    set_server("PHP_SELF", Some("vendor/bin/phpunit"));
    let mut output = BufferedOutput::new(Some(VERBOSITY_NORMAL), true, None);
    let options = DescribeOptions {
        raw_output: Some(options.raw_output.unwrap_or(true)),
        terminal_width: Some(options.terminal_width.unwrap_or(usize::MAX)),
        ..options
    };
    descriptor
        .describe(&mut output, object.describable(), &options, &mut None)
        .unwrap();
    output.fetch()
}

/// `assertDescription($expectedDescription, $describedObject, $options)`.
pub fn assert_description(
    descriptor: &mut dyn DescriptorInterface,
    format: &str,
    name: &str,
    object: &mut Object,
    options: DescribeOptions,
) {
    let expected = fixture(&format!("{name}.{format}"));
    let actual = describe(descriptor, object, options);
    assert_eq!(
        normalize_output(&expected),
        normalize_output(&actual),
        "{name}.{format}"
    );
}

/// `assertDescription()` for each object of a data provider.
/// A new descriptor for each, as `getDescriptor()` makes.
pub fn assert_descriptions<D: DescriptorInterface + Default>(
    format: &str,
    objects: Vec<(&'static str, Object)>,
) {
    for (name, mut object) in objects {
        assert_description(
            &mut D::default(),
            format,
            name,
            &mut object,
            DescribeOptions::default(),
        );
    }
}

/// `testDescribeCommandWithHiddenOptions()`.
pub fn assert_hidden_options<D: DescriptorInterface + Default>(format: &str) {
    assert_description(
        &mut D::default(),
        format,
        "command_5_with_hidden_options",
        &mut Object::Command(descriptor_command5()),
        DescribeOptions {
            show_hidden_options: true,
            ..DescribeOptions::default()
        },
    );
}

/// `testDescribeApplication()` for each application of the provider.
pub fn assert_application_descriptions<D: DescriptorInterface + Default>(
    format: &str,
    objects: Vec<(&'static str, Object)>,
) {
    for (name, mut object) in objects {
        if let Object::Application(application) = &mut object {
            // the "completion" command has dynamic help information depending on the shell
            application.find("completion").unwrap().lock().set_help("");
        }
        assert_description(
            &mut D::default(),
            format,
            name,
            &mut object,
            DescribeOptions::default(),
        );
    }
}

/// `testDescribeInputOptionWithZeroShortcut()`.
pub fn assert_zero_shortcut<D: DescriptorInterface + Default>() {
    let option = option(
        "zero",
        Shortcut::One("0"),
        input_option::VALUE_NONE,
        "",
        Value::Null,
    );
    let mut object = Object::InputOption(option);
    let description = describe(&mut D::default(), &mut object, DescribeOptions::default());
    assert!(description.contains("-0"), "{description}");
}
