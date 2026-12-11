//! Port of Symfony\Component\Messenger\Command\DebugCommand.php:
//! `debug:messenger`.
//!
//! PHP reads the class descriptions from the classes' doc comments by
//! reflection; here the caller gives the doc comments
//! ([`ClassDocComments`]), as a build step would collect them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/DebugCommand.php

use std::collections::HashMap;

use php_value::{PhpArray, Value};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::Result;

/// A handler of a message: its service id and its options.
pub type HandlerMapping = (String, PhpArray);

/// A bus and the handlers of each message class it dispatches.
pub type BusEntry = (String, Vec<(String, Vec<HandlerMapping>)>);

/// The handlers of each message class, by bus.
pub type BusMapping = Vec<BusEntry>;

/// The doc comments of classes (`ReflectionClass::getDocComment()`), by
/// class name.
pub type ClassDocComments = HashMap<String, String>;

/// `DebugCommand`.
pub struct DebugCommand {
    mapping: BusMapping,
    doc_comments: ClassDocComments,
}

impl DebugCommand {
    /// `new DebugCommand($mapping)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(mapping: BusMapping, doc_comments: ClassDocComments) -> Result<Command> {
        Command::with_handler(
            Self {
                mapping,
                doc_comments,
            },
            None,
        )
    }

    fn bus_names(&self) -> String {
        self.mapping
            .iter()
            .map(|(bus, _)| bus.as_str())
            .collect::<Vec<_>>()
            .join("\", \"")
    }

    /// `getClassDescription($class)`.
    fn get_class_description(&self, class: &str) -> String {
        self.doc_comments
            .get(class)
            .map_or_else(String::new, |doc_comment| class_description(doc_comment))
    }
}

/// `formatConditions($options, $serviceId)`.
fn format_conditions(options: &PhpArray, service_id: &str) -> String {
    let mut options = options.clone();
    // the alias MessengerPass generates is the service id, which is already displayed as the handler
    if options
        .get(&"alias".into())
        .and_then(Value::to_php_string)
        .is_some_and(|alias| alias.as_bytes() == service_id.as_bytes())
    {
        options.remove(&"alias".into());
    }

    if options.is_empty() {
        return String::new();
    }

    let options_mapping: Vec<String> = options
        .iter()
        .map(|(key, value)| {
            let value = value
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let key = match key {
                php_value::Key::Int(i) => i.to_string(),
                php_value::Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            format!("{key}={value}")
        })
        .collect();

    format!(" (when {})", options_mapping.join(", "))
}

/// PHP's `\s`: space, `\t`, `\n`, `\v`, `\f`, `\r`.
const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// The end of the whitespace run starting at `from`.
fn space_run_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..]
        .iter()
        .position(|&b| !is_space(b))
        .map_or(bytes.len(), |offset| from + offset)
}

/// The start of the first match of `#\n\s*\*\s*[\n@]#`.
fn first_tag_or_paragraph(bytes: &[u8]) -> Option<usize> {
    (0..bytes.len()).find(|&start| {
        if bytes[start] != b'\n' {
            return false;
        }
        let star = space_run_end(bytes, start + 1);
        if bytes.get(star) != Some(&b'*') {
            return false;
        }
        let end = space_run_end(bytes, star + 1);
        bytes[star + 1..end].contains(&b'\n') || bytes.get(end) == Some(&b'@')
    })
}

/// `preg_replace('#\s*\n\s*\*\s*#', ' ', $text)`.
fn join_lines(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if is_space(bytes[i]) {
            let end = space_run_end(bytes, i);
            if bytes[i..end].contains(&b'\n') && bytes.get(end) == Some(&b'*') {
                out.push(b' ');
                i = space_run_end(bytes, end + 1);
                continue;
            }
            out.extend_from_slice(&bytes[i..end]);
            i = end;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// PHP's `trim()` characters.
const fn is_trimmed(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b)
}

/// `getClassDescription()` of a doc comment: its first paragraph, on one
/// line; empty when it starts with a tag.
fn class_description(doc_comment: &str) -> String {
    let bytes = doc_comment.as_bytes();
    if doc_comment.is_empty() {
        return String::new();
    }
    // substr($docComment, 3, -2)
    let body = if bytes.len() > 5 {
        &bytes[3..bytes.len() - 2]
    } else {
        &[][..]
    };
    let first = first_tag_or_paragraph(body).map_or(body, |end| &body[..end]);

    let trimmed_start = first
        .iter()
        .position(|&b| !is_trimmed(b))
        .map_or(&[][..], |start| &first[start..]);
    if trimmed_start.starts_with(b"@") {
        return String::new();
    }

    let joined = join_lines(first);
    let start = joined.iter().position(|&b| !is_trimmed(b));
    let end = joined.iter().rposition(|&b| !is_trimmed(b));
    match (start, end) {
        (Some(start), Some(end)) => String::from_utf8_lossy(&joined[start..=end]).into_owned(),
        _ => String::new(),
    }
}

impl CommandHandler for DebugCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\DebugCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "debug:messenger",
            Some("List messages you can dispatch using the message buses"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "bus",
                Some(OPTIONAL),
                &format!("The bus id (one of \"{}\")", self.bus_names()),
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command displays all messages that can be\n",
                "dispatched using the message buses:\n",
                "\n",
                "  <info>php %command.full_name%</info>\n",
                "\n",
                "Or for a specific bus only:\n",
                "\n",
                "  <info>php %command.full_name% command_bus</info>\n",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let bus = input.get_argument("bus")?;
        let mut io = SymfonyStyle::new(input, output)?;
        io.title("Messenger")?;

        let mapping: Vec<&BusEntry> = if bus.is_truthy() {
            let bus = bus
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let Some(entry) = self.mapping.iter().find(|(name, _)| *name == bus) else {
                return Err(ConsoleError::Thrown(php_value::Thrown::new(
                    "Symfony\\Component\\Messenger\\Exception\\RuntimeException",
                    format!(
                        "Bus \"{bus}\" does not exist. Known buses are \"{}\".",
                        self.bus_names()
                    ),
                    0,
                )));
            };
            vec![entry]
        } else {
            self.mapping.iter().collect()
        };

        for (bus, handlers_by_message) in mapping {
            io.section(&OutputFormatter::escape(bus))?;

            let mut table_rows = Vec::new();
            for (message, handlers) in handlers_by_message {
                let description = self.get_class_description(message);
                if !description.is_empty() {
                    table_rows.push(Row::cells([format!(
                        "<comment>{}</>",
                        OutputFormatter::escape(&description)
                    )]));
                }

                table_rows.push(Row::cells([format!(
                    "<fg=cyan>{}</fg=cyan>",
                    OutputFormatter::escape(message)
                )]));
                for (handler, options) in handlers {
                    table_rows.push(Row::cells([format!(
                        "    handled by <info>{}</>{}",
                        OutputFormatter::escape(handler),
                        OutputFormatter::escape(&format_conditions(options, handler))
                    )]));
                    let handler_description = self.get_class_description(handler);
                    if !handler_description.is_empty() {
                        table_rows.push(Row::cells([format!(
                            "               <comment>{}</>",
                            OutputFormatter::escape(&handler_description)
                        )]));
                    }
                }
                table_rows.push(Row::cells([""]));
            }

            if table_rows.is_empty() {
                io.warning(&[&format!("No handled message found in bus \"{bus}\".")])?;
            } else {
                io.text(&["The following messages can be dispatched:"])?;
                io.new_line(1)?;
                io.table(Vec::new(), table_rows)?;
            }
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("bus") {
            suggestions.suggest_values(
                &self
                    .mapping
                    .iter()
                    .map(|(bus, _)| Value::from(bus.as_str()))
                    .collect::<Vec<_>>(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::class_description;

    /// What PHP 8.4.27 gives for these doc comments.
    #[test]
    fn descriptions_of_doc_comments() {
        assert_eq!(
            "Used whenever a test needs to show a message with a class description.",
            class_description(
                "/**\n * Used whenever a test needs to show a message with a class description.\n */"
            )
        );
        assert_eq!("", class_description("/** @internal */"));
        assert_eq!(
            "First line second line.",
            class_description("/**\n * First line\n * second line.\n *\n * Details.\n */")
        );
        assert_eq!(
            "Summary",
            class_description("/**\n * Summary\n * @author Someone\n */")
        );
        assert_eq!(
            "Spaced",
            class_description("/**\n  *   Spaced\n\n *  @tag x\n */")
        );
        assert_eq!("One line", class_description("/** One line */"));
    }
}
