//! Port of Symfony\Component\Console\Descriptor\TextDescriptor.php: the
//! `txt` format, the help and lists a terminal shows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Descriptor/TextDescriptor.php

use php2rs_compatibility_tools::value::json::{
    self, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE,
};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::application_description::{ApplicationDescription, GLOBAL_NAMESPACE};
use super::descriptor::{
    Current, Describable, DescribeOptions, Descriptor, DescriptorInterface, describes_something,
    remove_hidden_options, replace_line_breaks, truthy, truthy_opt, write,
};
use crate::application::{Application, ApplicationHandle, SharedCommand};
use crate::command::command::Command;
use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;
use crate::helper::helper::Helper;
use crate::helper::output_wrapper::OutputWrapper;
use crate::input::input_argument::InputArgument;
use crate::input::input_definition::{InputDefinition, Item};
use crate::input::input_option::InputOption;
use crate::output::output::OutputInterface;
use crate::php::strip_tags;
use crate::terminal::Terminal;

const MIN_DESCRIPTION_WIDTH: i64 = 20;
const FALLBACK_DESCRIPTION_INDENT: usize = 6;

/// `getTerminalWidth($options)`.
fn terminal_width(output: &dyn OutputInterface, options: &DescribeOptions) -> i64 {
    if let Some(width) = options.terminal_width {
        i64::try_from(width).unwrap_or(i64::MAX)
    } else if output.is_terminal() {
        Terminal.get_width()
    } else {
        i64::MAX
    }
}

/// `wrapText($text, $width, $indent)`.
fn wrap_text(text: &str, width: i64, indent: usize) -> Result<String> {
    // 65535 is the PCRE quantifier limit OutputWrapper builds its pattern from; wider means no wrapping anyway
    let text = if (1..=65535).contains(&width) {
        // measures the visible width: formatter tags and multibyte characters do not count
        OutputWrapper::default().wrap(text, width, "\n")?
    } else {
        text.to_owned()
    };

    Ok(text
        .replace("\r\n", "\n")
        .replace('\n', &format!("\n{}", " ".repeat(indent))))
}

/// `synopsis` and its wrapped description: beside it, or below it when the
/// terminal is too narrow. `spacing_width` fills the column of the
/// synopses, of `total_width` columns.
fn with_description(
    synopsis: &str,
    description: &str,
    spacing_width: usize,
    total_width: usize,
    terminal_width: i64,
) -> Result<String> {
    // + 4 = 2 spaces before the synopsis, 2 spaces after it
    let description_indent = total_width + 4;
    let columns = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    let available_width = terminal_width - columns(description_indent);

    Ok(if available_width >= MIN_DESCRIPTION_WIDTH {
        format!(
            "  {synopsis}  {}{}",
            " ".repeat(spacing_width),
            wrap_text(description, available_width, description_indent)?
        )
    } else {
        format!(
            "  {synopsis}\n{}{}",
            " ".repeat(FALLBACK_DESCRIPTION_INDENT),
            wrap_text(
                description,
                (terminal_width - columns(FALLBACK_DESCRIPTION_INDENT)).max(1),
                FALLBACK_DESCRIPTION_INDENT
            )?
        )
    })
}

/// `getSubCommands($application, $path)`: the sub-command segments below
/// the given path, with their description.
fn sub_commands(application: &mut Application, path: &str) -> Result<Vec<(String, String)>> {
    let mut children: Vec<(String, String)> = Vec::new();
    for (name, child) in application.all(Some(path))? {
        if child.name().as_deref() != Some(name.as_str()) || child.is_hidden() {
            continue;
        }
        let rest = name.get(path.len() + 1..).unwrap_or_default();
        let segment = rest.split(':').next().unwrap_or_default();
        let position = children
            .iter()
            .position(|(s, _)| s == segment)
            .unwrap_or_else(|| {
                children.push((segment.to_owned(), String::new()));
                children.len() - 1
            });
        if segment == rest {
            children[position].1 = child.description();
        }
    }
    Ok(children)
}

/// Whether a registered command collapses the tree below its name, which
/// `name` is in.
fn is_collapsed(commands: &[(String, SharedCommand)], name: &str) -> bool {
    name.match_indices(':')
        .any(|(at, _)| at > 0 && commands.iter().any(|(n, _)| *n == name[..at]))
}

/// `TextDescriptor`.
#[derive(Debug, Default)]
pub struct TextDescriptor;

impl DescriptorInterface for TextDescriptor {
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

/// `writeText($content, $options)`.
fn write_text(
    output: &mut dyn OutputInterface,
    content: &str,
    options: Option<&DescribeOptions>,
) -> Result<()> {
    let raw_text = options.is_some_and(|o| o.raw_text);
    let decorated = options.and_then(|o| o.raw_output).is_none_or(|raw| !raw);
    if raw_text {
        write(output, &strip_tags(content), decorated)
    } else {
        write(output, content, decorated)
    }
}

/// `null !== $default && (!\is_array($default) || \count($default))`.
pub(crate) fn has_default(default: &Value) -> bool {
    match default {
        Value::Null => false,
        Value::Array(array) => !array.is_empty(),
        _ => true,
    }
}

/// `\INF === $default`.
pub(crate) fn is_inf(default: &Value) -> bool {
    matches!(default, Value::Float(f) if *f == f64::INFINITY)
}

/// `formatDefaultValue($default)`.
fn format_default_value(default: &Value) -> String {
    if is_inf(default) {
        return "INF".to_owned();
    }

    let escape = |value: &Value| match value {
        Value::String(s) => Value::from(OutputFormatter::escape(&s.to_string_lossy())),
        other => other.clone(),
    };
    let default = match default {
        Value::Array(array) => {
            let mut escaped = PhpArray::new();
            for (key, value) in array {
                escaped.insert(key.clone(), escape(value));
            }
            Value::Array(escaped)
        }
        other => escape(other),
    };

    // json_encode() returns false on failure, which str_replace() reads as ""
    let encoded = json::encode(
        &default,
        JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE,
        512,
    )
    .ok()
    .and_then(|e| e.json)
    .unwrap_or_default();
    encoded.replace("\\\\", "\\")
}

/// `getCommandAliasesText($command)`.
fn command_aliases_text(command: &SharedCommand) -> String {
    let aliases = command.aliases();
    if aliases.is_empty() {
        String::new()
    } else {
        format!("[{}] ", aliases.join("|"))
    }
}

/// `getColumnWidth($commands)` for commands.
fn column_width_of_commands(commands: &[(String, SharedCommand)]) -> usize {
    let widths = commands.iter().flat_map(|(_, command)| {
        std::iter::once(Helper::width(&command.name().unwrap_or_default()))
            .chain(command.aliases().into_iter().map(|a| Helper::width(&a)))
    });
    widths.max().map_or(0, |w| w + 2)
}

/// `getColumnWidth($commands)` for names.
fn column_width_of_names<'a>(names: impl Iterator<Item = &'a str>) -> usize {
    names.map(Helper::width).max().map_or(0, |w| w + 2)
}

/// `calculateTotalWidthForOptions($options)`.
fn calculate_total_width_for_options<'a>(options: impl Iterator<Item = &'a InputOption>) -> usize {
    let mut total_width = 0;
    for option in options {
        // "-" + shortcut + ", --" + name
        let name = Helper::width(option.get_name());
        let mut name_length =
            1 + Helper::width(option.get_shortcut().unwrap_or("")).max(1) + 4 + name;
        if option.is_negatable() {
            name_length += 6 + name; // |--no- + name
        } else if option.accept_value() {
            let mut value_length = 1 + name; // = + value
            value_length += if option.is_value_optional() { 2 } else { 0 }; // [ + ]

            name_length += value_length;
        }
        total_width = total_width.max(name_length);
    }
    total_width
}

/// `sprintf("%-{$width}s", $string)`: padded to a length in bytes.
fn pad_bytes(string: &str, width: usize) -> String {
    format!("{string}{}", " ".repeat(width.saturating_sub(string.len())))
}

impl Descriptor for TextDescriptor {
    fn describe_input_argument(
        &mut self,
        output: &mut dyn OutputInterface,
        argument: &InputArgument,
        options: &DescribeOptions,
    ) -> Result<()> {
        let default = if has_default(argument.get_default()) {
            format!(
                "<comment> [default: {}]</comment>",
                format_default_value(argument.get_default())
            )
        } else {
            String::new()
        };

        let name_width = Helper::width(argument.get_name());
        let total_width = options.total_width.unwrap_or(name_width);
        let spacing_width = total_width.saturating_sub(name_width);

        let description = replace_line_breaks(argument.get_description(), "\n");
        let text = with_description(
            &format!("<info>{}</info>", argument.get_name()),
            &format!("{description}{default}"),
            spacing_width,
            total_width,
            terminal_width(output, options),
        )?;
        write_text(output, &text, Some(options))
    }

    fn describe_input_option(
        &mut self,
        output: &mut dyn OutputInterface,
        option: &InputOption,
        options: &DescribeOptions,
    ) -> Result<()> {
        let default = if option.accept_value() && has_default(option.get_default()) {
            format!(
                "<comment> [default: {}]</comment>",
                format_default_value(option.get_default())
            )
        } else {
            String::new()
        };

        let mut value = String::new();
        if option.accept_value() {
            value = format!("={}", option.get_name().to_uppercase());

            if option.is_value_optional() {
                value = format!("[{value}]");
            }
        }

        let total_width = options
            .total_width
            .unwrap_or_else(|| calculate_total_width_for_options(std::iter::once(option)));
        let shortcut = match option.get_shortcut() {
            Some(shortcut) => format!("-{shortcut}, "),
            None => "    ".to_owned(),
        };
        let synopsis = if option.is_negatable() {
            format!("{shortcut}--{0}|--no-{0}", option.get_name())
        } else {
            format!("{shortcut}--{}{value}", option.get_name())
        };

        let spacing_width = total_width.saturating_sub(Helper::width(&synopsis));

        let style = if option.is_deprecated() {
            "fg=gray"
        } else {
            "info"
        };
        let mut description = String::new();
        if option.is_deprecated() {
            description.push_str("[deprecated] ");
        }
        if option.is_hidden() {
            description.push_str("[hidden] ");
        }
        description.push_str(option.get_description());
        let mut description = replace_line_breaks(
            description.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']),
            "\n",
        );
        description.push_str(&default);
        if option.is_array() {
            description.push_str("<comment> (multiple values allowed)</comment>");
        }

        let text = with_description(
            &format!("<{style}>{synopsis}</{style}>"),
            &description,
            spacing_width,
            total_width,
            terminal_width(output, options),
        )?;
        write_text(output, &text, Some(options))
    }

    fn describe_input_definition(
        &mut self,
        output: &mut dyn OutputInterface,
        definition: &InputDefinition,
        options: &DescribeOptions,
    ) -> Result<()> {
        let input_options = remove_hidden_options(definition.get_options(), options);
        let mut total_width = calculate_total_width_for_options(input_options.iter().copied());
        for argument in definition.get_arguments() {
            total_width = total_width.max(Helper::width(argument.get_name()));
        }
        let with_width = DescribeOptions {
            total_width: Some(total_width),
            ..options.clone()
        };

        if !definition.get_arguments().is_empty() {
            write_text(output, "<comment>Arguments:</comment>", Some(options))?;
            write_text(output, "\n", None)?;
            for argument in definition.get_arguments() {
                self.describe_input_argument(output, argument, &with_width)?;
                write_text(output, "\n", None)?;
            }
        }

        if !input_options.is_empty() {
            if !definition.get_arguments().is_empty() {
                write_text(output, "\n", None)?;
            }
            let mut later_options = Vec::new();

            write_text(output, "<comment>Options:</comment>", Some(options))?;
            for option in input_options {
                if option.get_shortcut().unwrap_or("").len() > 1 {
                    later_options.push(option);
                    continue;
                }
                write_text(output, "\n", None)?;
                self.describe_input_option(output, option, &with_width)?;
            }
            for option in later_options {
                write_text(output, "\n", None)?;
                self.describe_input_option(output, option, &with_width)?;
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
        command.merge_application_definition(false)?;
        let terminal_width = terminal_width(output, options);

        let description = command.get_description().to_owned();
        if truthy(&description) {
            write_text(output, "<comment>Description:</comment>", Some(options))?;
            write_text(output, "\n", None)?;
            let wrapped = wrap_text(&description, terminal_width - 2, 2)?;
            write_text(output, &format!("  {wrapped}"), None)?;
            write_text(output, "\n\n", None)?;
        }

        write_text(output, "<comment>Usage:</comment>", Some(options))?;
        let usages = std::iter::once(command.get_synopsis(true))
            .chain(command.get_aliases().iter().cloned())
            .chain(command.get_usages().iter().cloned())
            .collect::<Vec<_>>();
        for usage in usages {
            write_text(output, "\n", None)?;
            write_text(
                output,
                &format!("  {}", OutputFormatter::escape(&usage)),
                Some(options),
            )?;
        }
        write_text(output, "\n", None)?;

        let definition = command.get_definition().clone();
        if describes_something(&definition, options) {
            write_text(output, "\n", None)?;
            self.describe_input_definition(output, &definition, options)?;
            write_text(output, "\n", None)?;
        }

        let help = command.get_processed_help();
        if truthy(&help) && help != description {
            write_text(output, "\n", None)?;
            write_text(output, "<comment>Help:</comment>", Some(options))?;
            write_text(output, "\n", None)?;
            write_text(
                output,
                &format!("  {}", wrap_text(&help, terminal_width - 2, 2)?),
                Some(options),
            )?;
            write_text(output, "\n", None)?;
        }

        let path = command.get_name().unwrap_or_default().to_owned();
        let application = command
            .get_application()
            .filter(|_| truthy(&path))
            .map(ApplicationHandle::application);
        let children = match application {
            Some(mut application) => sub_commands(&mut application, &path)?,
            None => Vec::new(),
        };
        if !children.is_empty() {
            let width = children.iter().map(|(segment, _)| Helper::width(segment));
            let width = width.max().unwrap_or_default();

            write_text(
                output,
                "\n<comment>Available sub-commands:</comment>",
                Some(options),
            )?;
            for (segment, child_description) in &children {
                write_text(output, "\n", None)?;
                write_text(
                    output,
                    &format!(
                        "  <info>{segment}</info>{}{child_description}",
                        " ".repeat(width - Helper::width(segment) + 2)
                    ),
                    Some(options),
                )?;
            }
            write_text(output, "\n", None)?;
        }
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "one function, as upstream's")]
    fn describe_application(
        &mut self,
        output: &mut dyn OutputInterface,
        application: &mut Application,
        options: &DescribeOptions,
        _: Current<'_, '_>,
    ) -> Result<()> {
        let described_namespace = options.namespace.as_deref();
        let mut description = ApplicationDescription::new(described_namespace, false);

        if options.raw_text {
            let commands = description.get_commands(application)?.to_vec();
            let width = column_width_of_commands(&commands);

            for (_, command) in &commands {
                write_text(
                    output,
                    &format!(
                        "{} {}",
                        pad_bytes(&command.name().unwrap_or_default(), width),
                        command.description()
                    ),
                    Some(options),
                )?;
                write_text(output, "\n", None)?;
            }
            return Ok(());
        }

        let terminal_width = terminal_width(output, options);

        let help = application.get_help();
        if !help.is_empty() {
            write_text(output, &format!("{help}\n\n"), Some(options))?;
        }

        write_text(output, "<comment>Usage:</comment>\n", Some(options))?;
        write_text(output, "  command [options] [arguments]\n\n", Some(options))?;

        let global_options = application
            .get_definition()?
            .get_options()
            .iter()
            .cloned()
            .map(Item::from)
            .collect();
        self.describe_input_definition(output, &InputDefinition::new(global_options)?, options)?;

        write_text(output, "\n", None)?;
        write_text(output, "\n", None)?;

        let mut commands = description.get_commands(application)?.to_vec();
        let namespaces = description.get_namespaces(application)?.to_vec();
        if !truthy_opt(described_namespace) {
            // a registered command collapses the tree below its name
            let all = commands.clone();
            commands.retain(|(name, _)| !is_collapsed(&all, name));
        }
        if truthy_opt(described_namespace)
            && let Some(described_namespace_info) = namespaces.first()
        {
            // make sure all alias commands are included when describing a specific namespace
            for name in &described_namespace_info.commands {
                let command = description.get_command(name)?;
                match commands.iter_mut().find(|(n, _)| n == name) {
                    Some(slot) => slot.1 = command,
                    None => commands.push((name.clone(), command)),
                }
            }
        }
        let find = |name: &str| commands.iter().find(|(n, _)| n == name).map(|(_, c)| c);

        // calculate max. width based on available commands per namespace
        let width = column_width_of_names(
            namespaces
                .iter()
                .flat_map(|namespace| namespace.commands.iter())
                .filter(|name| find(name).is_some())
                .map(String::as_str),
        );

        if let Some(described_namespace) = described_namespace.filter(|n| truthy(n)) {
            write_text(
                output,
                &format!(
                    "<comment>Available commands for the \"{described_namespace}\" namespace:</comment>"
                ),
                Some(options),
            )?;
        } else {
            write_text(
                output,
                "<comment>Available commands:</comment>",
                Some(options),
            )?;
        }

        for namespace in &namespaces {
            let names: Vec<&String> = namespace
                .commands
                .iter()
                .filter(|name| find(name).is_some())
                .collect();

            if names.is_empty() {
                continue;
            }

            if !truthy_opt(described_namespace) && namespace.id != GLOBAL_NAMESPACE {
                write_text(output, "\n", None)?;
                write_text(
                    output,
                    &format!(" <comment>{}</comment>", namespace.id),
                    Some(options),
                )?;
            }

            for name in names {
                write_text(output, "\n", None)?;
                let spacing_width = width.saturating_sub(Helper::width(name));
                let Some(command) = find(name) else {
                    continue;
                };
                let command_aliases = if command.name().as_deref() == Some(name.as_str()) {
                    command_aliases_text(command)
                } else {
                    String::new()
                };
                let mut description = format!("{command_aliases}{}", command.description());
                let description_indent = width + 2;
                let available_width =
                    terminal_width - i64::try_from(description_indent).unwrap_or(i64::MAX);

                if available_width > 0 {
                    description = wrap_text(&description, available_width, description_indent)?;
                }

                write_text(
                    output,
                    &format!(
                        "  <info>{name}</info>{}{description}",
                        " ".repeat(spacing_width)
                    ),
                    Some(options),
                )?;
            }
        }

        write_text(output, "\n", None)
    }
}
