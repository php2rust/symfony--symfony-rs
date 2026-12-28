//! Port of Symfony\Component\Console\Descriptor\JsonDescriptor.php: the
//! `json` format. The data is built as PHP arrays and written with
//! `json_encode()` (`php2rs_compatibility_tools::value::json`), so keys, order and escapes are
//! PHP's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Descriptor/JsonDescriptor.php

use php2rs_compatibility_tools::value::json::{self, EncodeFailure};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::application_description::ApplicationDescription;
use super::descriptor::{
    Current, Describable, DescribeOptions, Descriptor, DescriptorInterface, remove_hidden_options,
    replace_line_breaks, truthy_opt, with_command, write,
};
use super::text_descriptor::is_inf;
use crate::application::Application;
use crate::command::command::Command;
use crate::exception::{ConsoleError, Result};
use crate::input::input_argument::InputArgument;
use crate::input::input_definition::InputDefinition;
use crate::input::input_option::InputOption;
use crate::output::output::OutputInterface;

/// `JsonDescriptor`.
#[derive(Debug, Default)]
pub struct JsonDescriptor;

impl DescriptorInterface for JsonDescriptor {
    fn describe(
        &mut self,
        output: &mut dyn OutputInterface,
        object: Describable<'_>,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        self.describe_object(output, object, options, current)
    }
}

/// `writeData($data, $options)`.
fn write_data(
    output: &mut dyn OutputInterface,
    data: PhpArray,
    options: &DescribeOptions,
) -> Result<()> {
    let flags = options.json_encoding;

    // json_encode() returns false on failure, written as ""
    let json = match json::encode(&Value::Array(data), flags, 512) {
        Ok(encoded) => encoded.json.unwrap_or_default(),
        Err(EncodeFailure::Json { error, .. }) => {
            return Err(ConsoleError::thrown_at(
                "JsonException",
                error.message(),
                error.code(),
                None,
                None,
            ));
        }
        Err(EncodeFailure::Thrown(thrown)) => return Err(ConsoleError::Thrown(thrown)),
    };
    write(output, &json, false)
}

fn array<const N: usize>(entries: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// `\INF === $default ? 'INF' : $default`.
fn default_data(default: &Value) -> Value {
    if is_inf(default) {
        "INF".into()
    } else {
        default.clone()
    }
}

/// `getInputArgumentData($argument)`.
fn input_argument_data(argument: &InputArgument) -> PhpArray {
    array([
        ("name", argument.get_name().into()),
        ("is_required", argument.is_required().into()),
        ("is_array", argument.is_array().into()),
        (
            "description",
            replace_line_breaks(argument.get_description(), " ").into(),
        ),
        ("default", default_data(argument.get_default())),
    ])
}

/// `getInputOptionData($option, $negated)`.
fn input_option_data(option: &InputOption, negated: bool) -> PhpArray {
    if negated {
        let default = option.get_default();
        return array([
            ("name", format!("--no-{}", option.get_name()).into()),
            ("shortcut", "".into()),
            ("accept_value", false.into()),
            ("is_value_required", false.into()),
            ("is_multiple", false.into()),
            ("is_deprecated", option.is_deprecated().into()),
            ("is_hidden", option.is_hidden().into()),
            (
                "description",
                format!("Negate the \"--{}\" option", option.get_name()).into(),
            ),
            (
                "default",
                if default.is_null() {
                    Value::Null
                } else {
                    (!default.is_truthy()).into()
                },
            ),
        ]);
    }
    let shortcut = option
        .get_shortcut()
        .map_or_default(|shortcut| format!("-{}", shortcut.replace('|', "|-")));
    array([
        ("name", format!("--{}", option.get_name()).into()),
        ("shortcut", shortcut.into()),
        ("accept_value", option.accept_value().into()),
        ("is_value_required", option.is_value_required().into()),
        ("is_multiple", option.is_array().into()),
        ("is_deprecated", option.is_deprecated().into()),
        ("is_hidden", option.is_hidden().into()),
        (
            "description",
            replace_line_breaks(option.get_description(), " ").into(),
        ),
        ("default", default_data(option.get_default())),
    ])
}

/// `getInputDefinitionData($definition, $options)`.
fn input_definition_data(definition: &InputDefinition, options: &DescribeOptions) -> PhpArray {
    let mut input_arguments = PhpArray::new();
    for argument in definition.get_arguments() {
        input_arguments.insert(argument.get_name(), input_argument_data(argument).into());
    }

    let mut input_options = PhpArray::new();
    for option in remove_hidden_options(definition.get_options(), options) {
        input_options.insert(option.get_name(), input_option_data(option, false).into());
        if option.is_negatable() {
            input_options.insert(
                format!("no-{}", option.get_name()),
                input_option_data(option, true).into(),
            );
        }
    }

    array([
        ("arguments", input_arguments.into()),
        ("options", input_options.into()),
    ])
}

/// A name as PHP holds it, an array key: a decimal integer is an `int`.
fn key_value(name: &str) -> Value {
    Key::from(name).into()
}

fn strings(list: impl IntoIterator<Item = String>) -> Value {
    PhpArray::list(list.into_iter().map(Value::from)).into()
}

/// `getCommandData($command, $options)`.
fn command_data(command: &mut Command, options: &DescribeOptions) -> Result<PhpArray> {
    let mut data = array([
        ("name", command.get_name().map_or(Value::Null, Value::from)),
        ("description", command.get_description().into()),
    ]);

    if options.short {
        data.insert("usage", strings(command.get_aliases().to_vec()));
    } else {
        command.merge_application_definition(false)?;

        let usage = std::iter::once(command.get_synopsis(false))
            .chain(command.get_usages().iter().cloned())
            .chain(command.get_aliases().iter().cloned());
        data.insert("usage", strings(usage));
        data.insert("help", command.get_processed_help().into());
        data.insert(
            "definition",
            input_definition_data(command.get_definition(), options).into(),
        );
    }

    data.insert("hidden", command.is_hidden().into());

    Ok(data)
}

impl Descriptor for JsonDescriptor {
    fn describe_input_argument(
        &mut self,
        output: &mut dyn OutputInterface,
        argument: &InputArgument,
        options: &DescribeOptions,
    ) -> Result<()> {
        write_data(output, input_argument_data(argument), options)
    }

    fn describe_input_option(
        &mut self,
        output: &mut dyn OutputInterface,
        option: &InputOption,
        options: &DescribeOptions,
    ) -> Result<()> {
        write_data(output, input_option_data(option, false), options)?;
        if option.is_negatable() {
            write_data(output, input_option_data(option, true), options)?;
        }
        Ok(())
    }

    fn describe_input_definition(
        &mut self,
        output: &mut dyn OutputInterface,
        definition: &InputDefinition,
        options: &DescribeOptions,
    ) -> Result<()> {
        write_data(output, input_definition_data(definition, options), options)
    }

    fn describe_command(
        &mut self,
        output: &mut dyn OutputInterface,
        command: &mut Command,
        options: &DescribeOptions,
    ) -> Result<()> {
        let data = command_data(command, options)?;
        write_data(output, data, options)
    }

    fn describe_application(
        &mut self,
        output: &mut dyn OutputInterface,
        application: &mut Application,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        let described_namespace = options.namespace.as_deref();
        let mut description = ApplicationDescription::new(described_namespace, true);
        let mut commands = Vec::new();

        for (_, command) in description.get_commands(application)?.to_vec() {
            let data = with_command(&command, current, |command, _| {
                command_data(command, options)
            })?;
            commands.push(Value::from(data));
        }

        let mut data = PhpArray::new();
        let name = application.get_name();
        if name != "UNKNOWN" {
            let mut info = array([("name", name.into())]);
            let version = application.get_version();
            if version != "UNKNOWN" {
                info.insert("version", version.into());
            }
            data.insert("application", info.into());
        }

        data.insert("commands", PhpArray::list(commands).into());

        if let Some(namespace) = described_namespace.filter(|n| truthy_opt(Some(n))) {
            data.insert("namespace", namespace.into());
        } else {
            let namespaces = description.get_namespaces(application)?.iter().map(|n| {
                Value::from(array([
                    ("id", key_value(&n.id)),
                    (
                        "commands",
                        PhpArray::list(n.commands.iter().map(|c| key_value(c))).into(),
                    ),
                ]))
            });
            data.insert("namespaces", PhpArray::list(namespaces).into());
        }

        write_data(output, data, options)
    }
}
