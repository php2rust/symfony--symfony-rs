//! Port of Symfony\Component\Console\Descriptor\MarkdownDescriptor.php: the
//! `md` format.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Descriptor/MarkdownDescriptor.php

use php2rs_compatibility_tools::value as php_value;

use super::application_description::{ApplicationDescription, GLOBAL_NAMESPACE};
use super::descriptor::{
    Current, Describable, DescribeOptions, Descriptor, DescriptorInterface, describes_something,
    remove_hidden_options, replace_line_breaks, truthy, with_command, write,
};
use crate::application::Application;
use crate::command::command::Command;
use crate::exception::Result;
use crate::helper::helper::Helper;
use crate::input::input_argument::InputArgument;
use crate::input::input_definition::InputDefinition;
use crate::input::input_option::InputOption;
use crate::output::output::OutputInterface;
use crate::php::var_export;

/// `MarkdownDescriptor`.
#[derive(Debug, Default)]
pub struct MarkdownDescriptor;

impl DescriptorInterface for MarkdownDescriptor {
    /// `describe()`: undecorated while it describes.
    fn describe(
        &mut self,
        output: &mut dyn OutputInterface,
        object: Describable<'_>,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        let decorated = output.is_decorated();
        output.set_decorated(false);

        self.describe_object(output, object, options, current)?;

        output.set_decorated(decorated);
        Ok(())
    }
}

/// `write($content)`: decorated (formatted) by default.
fn write_md(output: &mut dyn OutputInterface, content: &str) -> Result<()> {
    write(output, content, true)
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

/// `$description ? preg_replace(...)."\n\n" : ''`.
fn description_block(description: &str) -> String {
    if truthy(description) {
        format!("{}\n\n", replace_line_breaks(description, "\n"))
    } else {
        String::new()
    }
}

/// `str_replace("\n", '', var_export($default, true))`.
pub(crate) fn exported_default(default: &php_value::Value) -> String {
    var_export(default).replace('\n', "")
}

/// `array_reduce($usages, fn ($carry, $usage) => $carry.$before.$usage.$after)`.
fn usage_list<'a>(usages: impl Iterator<Item = &'a str>, before: &str, after: &str) -> String {
    usages.fold(String::new(), |mut carry, usage| {
        carry.push_str(before);
        carry.push_str(usage);
        carry.push_str(after);
        carry
    })
}

impl Descriptor for MarkdownDescriptor {
    fn describe_input_argument(
        &mut self,
        output: &mut dyn OutputInterface,
        argument: &InputArgument,
        _: &DescribeOptions,
    ) -> Result<()> {
        let name = argument.get_name();
        write_md(
            output,
            &format!(
                "#### `{}`\n\n{}* Is required: {}\n* Is array: {}\n* Default: `{}`",
                if truthy(name) { name } else { "<none>" },
                description_block(argument.get_description()),
                yes_no(argument.is_required()),
                yes_no(argument.is_array()),
                exported_default(argument.get_default())
            ),
        )
    }

    fn describe_input_option(
        &mut self,
        output: &mut dyn OutputInterface,
        option: &InputOption,
        _: &DescribeOptions,
    ) -> Result<()> {
        let mut name = format!("--{}", option.get_name());
        if option.is_negatable() {
            name.push_str("|--no-");
            name.push_str(option.get_name());
        }
        if let Some(shortcut) = option.get_shortcut() {
            name.push_str("|-");
            name.push_str(&shortcut.replace('|', "|-"));
        }

        write_md(
            output,
            &format!(
                "#### `{name}`\n\n{}* Accept value: {}\n* Is value required: {}\n* Is multiple: {}\n* Is negatable: {}\n* Is deprecated: {}\n* Is hidden: {}\n* Default: `{}`",
                description_block(option.get_description()),
                yes_no(option.accept_value()),
                yes_no(option.is_value_required()),
                yes_no(option.is_array()),
                yes_no(option.is_negatable()),
                yes_no(option.is_deprecated()),
                yes_no(option.is_hidden()),
                exported_default(option.get_default())
            ),
        )
    }

    fn describe_input_definition(
        &mut self,
        output: &mut dyn OutputInterface,
        definition: &InputDefinition,
        options: &DescribeOptions,
    ) -> Result<()> {
        let show_arguments = !definition.get_arguments().is_empty();
        if show_arguments {
            write_md(output, "### Arguments")?;
            for argument in definition.get_arguments() {
                write_md(output, "\n\n")?;
                self.describe_input_argument(output, argument, options)?;
            }
        }

        let input_options = remove_hidden_options(definition.get_options(), options);
        if !input_options.is_empty() {
            if show_arguments {
                write_md(output, "\n\n")?;
            }

            write_md(output, "### Options")?;
            for option in input_options {
                write_md(output, "\n\n")?;
                self.describe_input_option(output, option, options)?;
            }
        }
        Ok(())
    }

    fn describe_command(
        &mut self,
        output: &mut dyn OutputInterface,
        command: &mut Command,
        options: &DescribeOptions,
    ) -> Result<()> {
        let name = command.get_name().unwrap_or_default().to_owned();
        let description = command.get_description();
        let description = if truthy(description) {
            format!("{description}\n\n")
        } else {
            String::new()
        };
        let heading = format!(
            "`{name}`\n{}\n\n{description}### Usage\n\n",
            "-".repeat(Helper::width(&name) + 2)
        );

        if options.short {
            let aliases = usage_list(
                command.get_aliases().iter().map(String::as_str),
                "* `",
                "`\n",
            );
            return write_md(output, &format!("{heading}{aliases}"));
        }

        command.merge_application_definition(false)?;

        let synopsis = command.get_synopsis(false);
        let usages = usage_list(
            std::iter::once(synopsis.as_str())
                .chain(command.get_aliases().iter().map(String::as_str))
                .chain(command.get_usages().iter().map(String::as_str)),
            "* `",
            "`\n",
        );
        write_md(output, &format!("{heading}{usages}"))?;

        let help = command.get_processed_help();
        if truthy(&help) {
            write_md(output, "\n")?;
            write_md(output, &help)?;
        }

        let definition = command.get_definition().clone();
        if describes_something(&definition, options) {
            write_md(output, "\n\n")?;
            self.describe_input_definition(output, &definition, options)?;
        }
        Ok(())
    }

    fn describe_application(
        &mut self,
        output: &mut dyn OutputInterface,
        application: &mut Application,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        let described_namespace = options.namespace.as_deref();
        let mut description = ApplicationDescription::new(described_namespace, false);
        let title = application_title(application);

        write_md(
            output,
            &format!("{title}\n{}", "=".repeat(Helper::width(&title))),
        )?;

        for namespace in description.get_namespaces(application)?.to_vec() {
            if namespace.id != GLOBAL_NAMESPACE {
                write_md(output, "\n\n")?;
                write_md(output, &format!("**{}:**", namespace.id))?;
            }

            write_md(output, "\n\n")?;
            let mut lines = Vec::new();
            for command_name in &namespace.commands {
                let anchor = description
                    .get_command(command_name)?
                    .name()
                    .unwrap_or_default()
                    .replace(':', "");
                lines.push(format!("* [`{command_name}`](#{anchor})"));
            }
            write_md(output, &lines.join("\n"))?;
        }

        for (_, command) in description.get_commands(application)?.to_vec() {
            write_md(output, "\n\n")?;
            with_command(&command, current, |command, _| {
                self.describe_command(output, command, options)
            })?;
        }
        Ok(())
    }
}

/// `getApplicationTitle($application)`.
fn application_title(application: &Application) -> String {
    let name = application.get_name();
    if name != "UNKNOWN" {
        let version = application.get_version();
        if version != "UNKNOWN" {
            return format!("{name} {version}");
        }

        return name;
    }

    "Console Tool".to_owned()
}
