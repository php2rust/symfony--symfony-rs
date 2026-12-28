//! Port of Symfony\Bundle\FrameworkBundle\Command\ConfigDumpReferenceCommand.php:
//! `config:dump-reference`, which dumps the default configuration of an
//! extension.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/ConfigDumpReferenceCommand.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::definition::dumper::xml_reference_dumper::XmlReferenceDumper;
use symfony_config::definition::dumper::yaml_reference_dumper::YamlReferenceDumper;
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_RAW, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::loader::lock;

use super::abstract_config_command::{
    config_error, find_extension, get_doc_url, has_configuration, list_bundles,
    list_non_bundle_extensions, resolve_aliased_path, validate_configuration,
};
use super::build_debug_container_trait::BuildDebugContainer;
use super::{application_kernel, constructor_error, text};

/// `ConfigDumpReferenceCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\ConfigDumpReferenceCommand";

/// `class ConfigDumpReferenceCommand extends AbstractConfigCommand`.
#[derive(Default)]
pub struct ConfigDumpReferenceCommand {
    debug_container: BuildDebugContainer,
    application: Option<ApplicationHandle>,
}

impl ConfigDumpReferenceCommand {
    /// `new ConfigDumpReferenceCommand()`.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self::default(), None)
    }

    /// `getAvailableFormatOptions()`.
    fn get_available_format_options() -> Vec<&'static str> {
        vec!["yaml", "xml"]
    }
}

impl CommandHandler for ConfigDumpReferenceCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "config:dump-reference",
            Some("Dump the default configuration for an extension"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.application = application.cloned();
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputArgument::new(
                "name",
                Some(OPTIONAL),
                "The Bundle name or the extension alias",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputArgument::new(
                "path",
                Some(OPTIONAL),
                "The configuration option path",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "format",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                &format!(
                    "The output format (\"{}\")",
                    Self::get_available_format_options().join("\", \"")
                ),
                Value::from("yaml"),
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command dumps the default configuration for an\n",
            "extension/bundle.\n",
            "\n",
            "Either the extension alias or bundle name can be used:\n",
            "\n",
            "  <info>%command.invocation% framework</info>\n",
            "  <info>%command.invocation% FrameworkBundle</info>\n",
            "\n",
            "The <info>--format</info> option specifies the format of the command output:\n",
            "\n",
            "  <info>%command.invocation% FrameworkBundle --format=json</info>\n",
            "\n",
            "For dumping a specific option, add its path as second argument (only available for the yaml format):\n",
            "\n",
            "  <info>%command.invocation% framework http_client.default_options</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let kernel = application_kernel(self.application.as_ref())?;
        let name = input.get_argument("name")?;
        let path = input.get_argument("path")?;
        let format = text(&input.get_option("format")?);

        if name.is_null() {
            let mut error_io = SymfonyStyle::new(input, output)?.get_error_style()?;
            list_bundles(&mut error_io, kernel.as_ref())?;
            list_non_bundle_extensions(&mut error_io, kernel.as_ref(), &mut self.debug_container)?;

            let invocation = format_escaped(Invoked::Command(command), None);
            error_io.comment(&[
                &format!("Provide the name of a bundle as the first argument of this command to dump its default configuration. (e.g. <comment>{invocation} FrameworkBundle</comment>)"),
                &format!("For dumping a specific option, add its path as the second argument of this command. (e.g. <comment>{invocation} FrameworkBundle http_client.default_options</comment> to dump the <comment>framework.http_client.default_options</comment> configuration)"),
            ])?;

            return Ok(0);
        }
        let mut name = text(&name);

        let mut extension = find_extension(&name, kernel.as_ref(), &mut self.debug_container)?;

        let container = self
            .debug_container
            .get_container_builder(kernel.as_ref())?;
        let mut path = (!path.is_null()).then(|| text(&path));

        let aliased = match &path {
            Some(path) => resolve_aliased_path(extension.as_ref(), path, &lock(&container))?,
            None => None,
        };
        if let Some((target, rest, alias_path)) = aliased {
            extension = target;
            path = rest;
            name = extension.get_alias();
            let io = SymfonyStyle::new(input, output)?;
            io.get_error_style()?.comment(&[&format!(
                "\"{alias_path}\" is an alias of the \"{name}\" configuration."
            )])?;
        }

        // `$extension->getConfiguration(...)` of an extension that has no
        // such method.
        if !has_configuration(extension.as_ref()) {
            return Err(ConsoleError::Thrown(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::getConfiguration()",
                    extension.class()
                ),
                0,
            )));
        }
        let configuration = extension.get_configuration(&[], &lock(&container));

        let configuration = validate_configuration(extension.as_ref(), configuration)?;

        let mut io = SymfonyStyle::new(input, output)?;
        if path.is_some() && format != "yaml" {
            let mut error_io = io.get_error_style()?;
            error_io.error(&["The \"path\" option is only available for the \"yaml\" format."])?;

            return Ok(1);
        }

        let mut message = if name == extension.get_alias() {
            format!("Default configuration for extension with alias: \"{name}\"")
        } else {
            format!("Default configuration for \"{name}\"")
        };

        if let Some(path) = &path {
            let _ = write!(message, " at path \"{path}\"");
        }

        let doc_url = get_doc_url(extension.as_ref(), &mut lock(&container))?;
        if let Some(doc_url) = doc_url {
            let _ = write!(message, " (see {doc_url})");
        }

        let dumped = match format.as_str() {
            "yaml" => {
                io.writeln_all(&[format!("# {message}")], OUTPUT_RAW)?;
                let mut dumper = YamlReferenceDumper::new();
                match &path {
                    None => dumper.dump(configuration.as_ref()),
                    Some(path) => dumper.dump_at_path(configuration.as_ref(), path.as_bytes()),
                }
            }
            "xml" => {
                io.writeln_all(&[format!("<!-- {message} -->")], OUTPUT_RAW)?;
                XmlReferenceDumper::new().dump(configuration.as_ref(), None)
            }
            _ => {
                io.writeln_all(&[message], 0)?;
                return Err(ConsoleError::InvalidArgument(format!(
                    "Supported formats are \"{}\".",
                    Self::get_available_format_options().join("\", \"")
                )));
            }
        }
        .map_err(|e| config_error(&e))?;

        io.writeln_all(&[String::from_utf8_lossy(&dumped).into_owned()], OUTPUT_RAW)?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("name") {
            let kernel = application_kernel(self.application.as_ref())?;
            // getAvailableExtensions()
            let container = self
                .debug_container
                .get_container_builder(kernel.as_ref())?;
            let extensions: Vec<Value> = lock(&container)
                .get_extensions()
                .keys()
                .map(Value::from)
                .collect();
            suggestions.suggest_values(&extensions);
            // getAvailableBundles()
            let bundles: Vec<Value> = kernel
                .get_bundles()
                .into_iter()
                .map(|(_, bundle)| Value::from(bundle.get_name().as_str()))
                .collect();
            suggestions.suggest_values(&bundles);
        }

        if input.must_suggest_option_values_for("format") {
            let formats: Vec<Value> = Self::get_available_format_options()
                .into_iter()
                .map(Value::from)
                .collect();
            suggestions.suggest_values(&formats);
        }
        Ok(())
    }
}

/// The constructor of `ConfigDumpReferenceCommand` for a container's class
/// registry: `new ConfigDumpReferenceCommand()`, the command as a PHP
/// object. The metadata the registry already has (recorded from PHP) is
/// kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|_: &PhpArray| {
            let command =
                ConfigDumpReferenceCommand::command().map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
