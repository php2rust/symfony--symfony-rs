//! Port of Symfony\Component\Console\Descriptor\ReStructuredTextDescriptor.php:
//! the `rst` format.
//!
//! Upstream's operator precedence in `describeInputArgument()` is kept:
//! an argument with a name is written as its name alone. The visible
//! namespaces accumulate over the calls on one descriptor, as upstream's
//! property does. An option description that is not ASCII is refused:
//! `UnicodeString::ascii()` needs ICU's transliterators
//! (symfony-string).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Descriptor/ReStructuredTextDescriptor.php

use symfony_string::UnicodeString;

use super::application_description::ApplicationDescription;
use super::descriptor::{
    Current, Describable, DescribeOptions, Descriptor, DescriptorInterface, describes_something,
    remove_hidden_options, replace_line_breaks, truthy, with_command, write,
};
use super::markdown_descriptor::exported_default;
use crate::application::{Application, SharedCommand};
use crate::command::command::Command;
use crate::exception::{ConsoleError, Result};
use crate::helper::helper::Helper;
use crate::input::input_argument::InputArgument;
use crate::input::input_definition::InputDefinition;
use crate::input::input_option::InputOption;
use crate::output::output::OutputInterface;

// <h1>
const PART_CHAR: &str = "=";
// <h2>
const CHAPTER_CHAR: &str = "-";
// <h3>
const SECTION_CHAR: &str = "~";
// <h4>
const SUBSECTION_CHAR: &str = ".";
// <h5>
const SUBSUBSECTION_CHAR: &str = "^";
// <h6>
const PARAGRAPHS_CHAR: &str = "\"";

/// `ReStructuredTextDescriptor`.
#[derive(Debug, Default)]
pub struct ReStructuredTextDescriptor {
    visible_namespaces: Vec<String>,
}

impl DescriptorInterface for ReStructuredTextDescriptor {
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
fn write_rst(output: &mut dyn OutputInterface, content: &str) -> Result<()> {
    write(output, content, true)
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

/// `str_repeat($char, Helper::width($title))`.
fn underline(character: &str, title: &str) -> String {
    character.repeat(Helper::width(title))
}

/// `(new UnicodeString($string))->ascii()`.
fn ascii(string: String) -> Result<String> {
    if string.is_ascii() {
        return Ok(string);
    }
    match UnicodeString::new(&string).ascii(&[]) {
        Ok(ascii) => Ok(ascii.into_string()),
        Err(e) => Err(ConsoleError::Logic(e.to_string())),
    }
}

/// `getNonDefaultOptions($definition)`.
fn non_default_options(definition: &InputDefinition) -> Vec<&InputOption> {
    let global_options = [
        "help",
        "silent",
        "quiet",
        "verbose",
        "version",
        "ansi",
        "no-interaction",
    ];
    definition
        .get_options()
        .iter()
        // Skip global options.
        .filter(|option| !global_options.contains(&option.get_name()))
        .collect()
}

/// `removeAliasesAndHiddenCommands($commands)`.
fn remove_aliases_and_hidden_commands(
    commands: Vec<(String, SharedCommand)>,
) -> Vec<(String, SharedCommand)> {
    commands
        .into_iter()
        .filter(|(key, command)| !command.is_hidden() && !command.aliases().contains(key))
        .filter(|(key, _)| key != "completion")
        .collect()
}

/// `array_reduce($usages, fn ($carry, $usage) => $carry.'- ``'.$usage.'``'."\n")`.
fn usage_list<'a>(usages: impl Iterator<Item = &'a str>) -> String {
    usages.fold(String::new(), |mut carry, usage| {
        carry.push_str("- ``");
        carry.push_str(usage);
        carry.push_str("``\n");
        carry
    })
}

impl ReStructuredTextDescriptor {
    /// `getApplicationTitle($application)`.
    fn application_title(application: &Application) -> String {
        let name = application.get_name();
        if name == "UNKNOWN" {
            return "Console Tool".to_owned();
        }
        let version = application.get_version();
        if version != "UNKNOWN" {
            return format!("{name} {version}");
        }

        name
    }

    /// `describeCommands($application, $options)`.
    fn describe_commands(
        &mut self,
        output: &mut dyn OutputInterface,
        application: &mut Application,
        options: &DescribeOptions,
        current: Current<'_, '_>,
    ) -> Result<()> {
        let title = "Commands";
        write_rst(
            output,
            &format!("\n\n{title}\n{}\n\n", underline(CHAPTER_CHAR, title)),
        )?;
        for namespace in self.visible_namespaces.clone() {
            let commands = if namespace == "_global" {
                let commands = application.all(Some(""))?;
                write_rst(
                    output,
                    &format!("Global\n{}\n\n", underline(SECTION_CHAR, "Global")),
                )?;
                commands
            } else {
                let commands = application.all(Some(&namespace))?;
                write_rst(
                    output,
                    &format!("{namespace}\n{}\n\n", underline(SECTION_CHAR, &namespace)),
                )?;
                commands
            };

            for (_, command) in remove_aliases_and_hidden_commands(commands) {
                with_command(&command, current, |command, _| {
                    self.describe_command(output, command, options)
                })?;
                write_rst(output, "\n\n")?;
            }
        }
        Ok(())
    }

    /// `createTableOfContents($description, $application)`.
    fn create_table_of_contents(
        &mut self,
        output: &mut dyn OutputInterface,
        description: &mut ApplicationDescription,
        application: &mut Application,
    ) -> Result<()> {
        self.set_visible_namespaces(description, application)?;
        let chapter_title = "Table of Contents";
        write_rst(
            output,
            &format!(
                "\n\n{chapter_title}\n{}\n\n",
                underline(CHAPTER_CHAR, chapter_title)
            ),
        )?;
        for namespace in &self.visible_namespaces {
            let commands = if namespace == "_global" {
                application.all(Some(""))?
            } else {
                let commands = application.all(Some(namespace))?;
                write_rst(output, "\n\n")?;
                write_rst(
                    output,
                    &format!("{namespace}\n{}\n\n", underline(SECTION_CHAR, namespace)),
                )?;
                commands
            };
            let commands = remove_aliases_and_hidden_commands(commands);

            write_rst(output, "\n\n")?;
            let lines: Vec<String> = commands
                .iter()
                .map(|(name, _)| format!("- `{name}`_"))
                .collect();
            write_rst(output, &lines.join("\n"))?;
        }
        Ok(())
    }

    /// `setVisibleNamespaces($description)`.
    fn set_visible_namespaces(
        &mut self,
        description: &mut ApplicationDescription,
        application: &mut Application,
    ) -> Result<()> {
        let commands = description.get_commands(application)?.to_vec();
        for namespace in description.get_namespaces(application)?.to_vec() {
            let visible = namespace.commands.iter().any(|command_name| {
                // If the array key does not exist, then this is an alias.
                commands
                    .iter()
                    .find(|(name, _)| name == command_name)
                    .is_some_and(|(_, command)| !command.is_hidden())
            });
            if !visible {
                // If the namespace contained only aliases or hidden commands, skip the namespace.
                continue;
            }
            self.visible_namespaces.push(namespace.id);
        }
        Ok(())
    }
}

impl Descriptor for ReStructuredTextDescriptor {
    fn describe_input_argument(
        &mut self,
        output: &mut dyn OutputInterface,
        argument: &InputArgument,
        _: &DescribeOptions,
    ) -> Result<()> {
        let name = argument.get_name();
        // `$name ?: '<none>'."\n".…`: the rest belongs to the `?:` fallback
        if truthy(name) {
            return write_rst(output, name);
        }
        let description = argument.get_description();
        let description = if truthy(description) {
            format!("{}\n\n", replace_line_breaks(description, "\n"))
        } else {
            String::new()
        };
        write_rst(
            output,
            &format!(
                "<none>\n{}\n\n{description}- **Is required**: {}\n- **Is array**: {}\n- **Default**: ``{}``",
                underline(PARAGRAPHS_CHAR, name),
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
        let mut name = format!("\\-\\-{}", option.get_name());
        if option.is_negatable() {
            name.push_str("|\\-\\-no-");
            name.push_str(option.get_name());
        }
        if let Some(shortcut) = option.get_shortcut() {
            name.push_str("|-");
            name.push_str(&shortcut.replace('|', "|-"));
        }

        let option_description = option.get_description();
        let option_description = if truthy(option_description) {
            format!("{}\n\n", replace_line_breaks(option_description, "\n\n"))
        } else {
            String::new()
        };
        let option_description = ascii(option_description)?;
        write_rst(
            output,
            &format!(
                "{name}\n{}\n\n{option_description}- **Accept value**: {}\n- **Is value required**: {}\n- **Is multiple**: {}\n- **Is negatable**: {}\n- **Is deprecated**: {}\n- **Is hidden**: {}\n- **Default**: ``{}``\n",
                underline(PARAGRAPHS_CHAR, &name),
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
            write_rst(
                output,
                &format!("Arguments\n{}", SUBSUBSECTION_CHAR.repeat(9)),
            )?;
            for argument in definition.get_arguments() {
                write_rst(output, "\n\n")?;
                self.describe_input_argument(output, argument, options)?;
            }
        }

        let input_options = remove_hidden_options(non_default_options(definition), options);
        if !input_options.is_empty() {
            if show_arguments {
                write_rst(output, "\n\n")?;
            }

            write_rst(
                output,
                &format!("Options\n{}\n\n", SUBSUBSECTION_CHAR.repeat(7)),
            )?;
            for option in input_options {
                self.describe_input_option(output, option, options)?;
                write_rst(output, "\n")?;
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

        if options.short {
            let aliases = usage_list(command.get_aliases().iter().map(String::as_str));
            return write_rst(
                output,
                &format!(
                    "``{name}``\n{}\n\n{description}Usage\n{}\n\n{aliases}",
                    underline(SUBSECTION_CHAR, &name),
                    PARAGRAPHS_CHAR.repeat(5)
                ),
            );
        }

        command.merge_application_definition(false)?;

        for alias in command.get_aliases().to_vec() {
            write_rst(output, &format!(".. _{alias}:\n\n"))?;
        }
        let synopsis = command.get_synopsis(false);
        let usages = usage_list(
            std::iter::once(synopsis.as_str())
                .chain(command.get_aliases().iter().map(String::as_str))
                .chain(command.get_usages().iter().map(String::as_str)),
        );
        write_rst(
            output,
            &format!(
                "{name}\n{}\n\n{description}Usage\n{}\n\n{usages}",
                underline(SUBSECTION_CHAR, &name),
                SUBSUBSECTION_CHAR.repeat(5)
            ),
        )?;

        let help = command.get_processed_help();
        if truthy(&help) {
            write_rst(output, "\n")?;
            write_rst(output, &help)?;
        }

        let definition = command.get_definition().clone();
        if describes_something(&definition, options) {
            write_rst(output, "\n\n")?;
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
        let mut description = ApplicationDescription::new(options.namespace.as_deref(), false);
        let title = Self::application_title(application);

        write_rst(
            output,
            &format!("{title}\n{}", underline(PART_CHAR, &title)),
        )?;
        self.create_table_of_contents(output, &mut description, application)?;
        self.describe_commands(output, application, options, current)
    }
}
