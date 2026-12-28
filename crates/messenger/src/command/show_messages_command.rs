//! Port of Symfony\Component\Messenger\Command\ShowMessagesCommand.php:
//! `messenger:show`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/ShowMessagesCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::helper::dumper::Dumper;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::question::question::Question;
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};

use super::abstract_failed_messages_command::{
    MESSAGE_DECODING_FAILED_EXCEPTION, escape, runtime, string,
};
use super::{Result, console_error, not_found};
use crate::Envelope;
use crate::container::ContainerInterface;
use crate::failure::{AcceptIncomplete, FailedMessageRepository};
use crate::stamp::simple::MessageDecodingFailedStamp;
use crate::transport::receiver::{ListableReceiverInterface, ReceiverInterface};
use crate::transport::serialization::php_serializer::PhpSerializer;

/// `ShowMessagesCommand`.
pub struct ShowMessagesCommand {
    receiver_locator: Arc<dyn ContainerInterface<dyn ReceiverInterface>>,
    receiver_names: Vec<String>,
    php_serializer: Option<Arc<PhpSerializer>>,
}

impl ShowMessagesCommand {
    /// `new ShowMessagesCommand($receiverLocator, $receiverNames,
    /// $phpSerializer)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        receiver_locator: Arc<dyn ContainerInterface<dyn ReceiverInterface>>,
        receiver_names: Vec<String>,
        php_serializer: Option<Arc<PhpSerializer>>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                receiver_locator,
                receiver_names,
                php_serializer,
            },
            None,
        )
    }

    /// `$receiver->all($max)`, or the messages of one class
    /// (`filterByClass($receiver, $class, $max)`).
    fn envelopes(
        &self,
        receiver: &dyn ListableReceiverInterface,
        max: Option<i64>,
        class_filter: Option<&str>,
    ) -> Result<Vec<Envelope>> {
        let _accept = AcceptIncomplete::new(self.php_serializer.as_ref());
        let Some(class) = class_filter else {
            return receiver.all(max).map_err(console_error);
        };

        let max = max.map(|max| usize::try_from(max).unwrap_or(0));
        if max == Some(0) {
            return Ok(Vec::new());
        }
        receiver
            .all_lazily(None)
            .filter(|envelope| {
                envelope
                    .as_ref()
                    .map_or(true, |envelope| envelope.message_class() == class)
            })
            .take(max.unwrap_or(usize::MAX))
            .map(|envelope| envelope.map_err(console_error))
            .collect()
    }

    /// `listMessages($receiver, $transportName, $io, $errorIo, $max,
    /// $classFilter)`: `invocation` is how to run this command.
    fn list_messages(
        &self,
        receiver: &dyn ListableReceiverInterface,
        transport_name: &str,
        styles: &mut StyleWithErrorStyle<'_>,
        max: i64,
        class_filter: Option<&str>,
        invocation: &str,
    ) -> Result<()> {
        if let Some(class) = class_filter {
            styles.error_io().comment(&[&format!(
                "Displaying only '{}' messages",
                OutputFormatter::escape(class)
            )])?;
        }

        let rows: Vec<Row> = self
            .envelopes(receiver, Some(max), class_filter)?
            .iter()
            .map(|envelope| {
                Row::cells([
                    Cell::from(escape(
                        string(&FailedMessageRepository::get_message_id(envelope)).as_bytes(),
                    )),
                    Cell::from(OutputFormatter::escape(envelope.message_class())),
                ])
            })
            .collect();

        let rows_count = rows.len();

        if rows_count == 0 {
            return styles.io().success(&["No pending messages were found."]);
        }

        styles
            .io()
            .table(vec![Cell::from("Id"), Cell::from("Class")], rows)?;

        if i64::try_from(rows_count).is_ok_and(|count| count == max) {
            styles
                .error_io()
                .comment(&[&format!("Showing first {max} messages.")])?;
        } else if class_filter.is_some() {
            styles
                .error_io()
                .comment(&[&format!("Showing {rows_count} message(s).")])?;
        }

        styles.error_io().comment(&[&format!(
            "Run <comment>{invocation} {} {{id}} -vv</comment> to see message details.",
            OutputFormatter::escape(transport_name)
        )])
    }

    /// `listMessagesPerClass($receiver, $io, $max, $classFilter)`.
    fn list_messages_per_class(
        &self,
        receiver: &dyn ListableReceiverInterface,
        io: &mut SymfonyStyle<'_>,
        max: Option<i64>,
        class_filter: Option<&str>,
    ) -> Result<()> {
        let mut count_per_class: Vec<(String, i64)> = Vec::new();

        for envelope in &self.envelopes(receiver, max, class_filter)? {
            let c = envelope.message_class();
            match count_per_class.iter_mut().find(|(class, _)| class == c) {
                Some((_, count)) => *count += 1,
                None => count_per_class.push((c.to_owned(), 1)),
            }
        }

        if count_per_class.is_empty() {
            return io.success(&["No pending messages were found."]);
        }

        let rows = count_per_class
            .into_iter()
            .map(|(class, count)| {
                Row::cells([
                    Cell::from(OutputFormatter::escape(&class)),
                    Cell::Value(Value::Int(count)),
                ])
            })
            .collect();
        io.table(vec![Cell::from("Class"), Cell::from("Count")], rows)
    }

    /// `showMessage($receiver, $id, $io, $errorIo)`.
    fn show_message(
        &self,
        receiver: &dyn ListableReceiverInterface,
        id: &PhpString,
        styles: &mut StyleWithErrorStyle<'_>,
    ) -> Result<()> {
        let envelope = {
            let _accept = AcceptIncomplete::new(self.php_serializer.as_ref());
            receiver
                .find(&Value::String(id.clone()))
                .map_err(console_error)?
        };
        let Some(envelope) = envelope else {
            return Err(runtime(format!(
                "The message \"{}\" was not found.",
                id.to_string_lossy()
            )));
        };

        styles.io().title("Message Details")?;

        let message_class = envelope.message_class();
        let last_message_decoding_failed = message_class == MESSAGE_DECODING_FAILED_EXCEPTION
            || envelope.last(MessageDecodingFailedStamp::CLASS).is_some();

        let mut rows = vec![Row::cells([
            Cell::from("Class"),
            Cell::from(OutputFormatter::escape(message_class)),
        ])];

        let id = FailedMessageRepository::get_message_id(&envelope);
        if !matches!(id, Value::Null) {
            rows.push(Row::cells([
                Cell::from("Message Id"),
                Cell::from(escape(string(&id).as_bytes())),
            ]));
        }

        styles.io().table(Vec::new(), rows)?;

        if styles.io().output().is_very_verbose() {
            styles.io().title("Message:")?;
            if last_message_decoding_failed {
                styles.error_io().error(&[
                    "The message could not be decoded. See below an APPROXIMATIVE representation of the class.",
                ])?;
            }
            let message = Dumper::new(styles.io().output())
                .dump(&Value::Object(envelope.get_message().clone()));
            styles.io().writeln_all(&[message], 0)
        } else {
            if last_message_decoding_failed {
                styles
                    .error_io()
                    .error(&["The message could not be decoded."])?;
            }
            styles.io().writeln_all(
                &[" Re-run command with <info>-vv</info> to see more message details."],
                0,
            )
        }
    }
}

/// The value of an option or argument that is not `null`.
fn optional(value: &Value) -> Option<String> {
    (!value.is_null()).then(|| string(value).to_string_lossy().into_owned())
}

impl CommandHandler for ShowMessagesCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\ShowMessagesCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "messenger:show",
            Some("Show one or more pending messages from a transport"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        for (name, description) in [
            ("transport", "Name of the transport to inspect"),
            ("id", "Specific message id to show"),
        ] {
            command.add_argument(
                name,
                Some(OPTIONAL),
                description,
                Value::Null,
                SuggestedValues::None,
            )?;
        }
        for (name, mode, description, default) in [
            (
                "max",
                VALUE_REQUIRED,
                "Maximum number of messages to list",
                Value::Int(50),
            ),
            (
                "stats",
                VALUE_NONE,
                "Display the message count by class",
                Value::Null,
            ),
            (
                "class-filter",
                VALUE_REQUIRED,
                "Filter by a specific class name",
                Value::Null,
            ),
        ] {
            command.add_option(
                name,
                Shortcut::None,
                Some(mode),
                description,
                default,
                SuggestedValues::None,
            )?;
        }
        command.set_help(concat!(
            "The <info>%command.name%</info> command shows messages that are pending in a transport:\n",
            "\n",
            "    <info>%command.invocation% <transport></info>\n",
            "\n",
            "Or look at a specific message by its id:\n",
            "\n",
            "    <info>%command.invocation% <transport> {id}</info>\n",
            "\n",
            "The listing can be narrowed down to a specific message class:\n",
            "\n",
            "    <info>%command.invocation% <transport> --class-filter='App\\Message\\SendEmail'</info>\n",
            "\n",
            "Use the <info>--stats</info> option to display the message count by class instead:\n",
            "\n",
            "    <info>%command.invocation% <transport> --stats</info>",
        ));
        Ok(())
    }

    fn interact(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        if self.receiver_names.is_empty() || input.get_argument("transport")?.is_truthy() {
            return Ok(());
        }
        let question = Question::choice(
            "Which transport do you want to inspect?",
            PhpArray::list(
                self.receiver_names
                    .iter()
                    .map(|name| Value::from(name.as_str())),
            ),
            Value::Int(0),
        )?;
        let answer = {
            let mut styles = SymfonyStyle::with_error_style(input, output)?;
            styles.error_io().ask_question(&question)?
        };
        input.set_argument("transport", answer)
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let id = input.get_argument("id")?;
        let class_filter = optional(&input.get_option("class-filter")?);
        let stats = input.get_option("stats")?.is_truthy();
        if !id.is_null() && (class_filter.is_some() || stats) {
            return Err(runtime(
                "You cannot specify a message id when using the \"--stats\" or \"--class-filter\" options."
                    .to_owned(),
            ));
        }

        let transport_name = input.get_argument("transport")?;
        if !transport_name.is_truthy() {
            return Err(runtime(
                "Please pass the name of the transport to inspect.".to_owned(),
            ));
        }
        let transport_name = string(&transport_name).to_string_lossy().into_owned();

        if !self.receiver_locator.has(&transport_name) {
            let mut message = format!("The \"{transport_name}\" transport does not exist.");
            if !self.receiver_names.is_empty() {
                message.push_str(" Valid transports are: ");
                message.push_str(&self.receiver_names.join(", "));
                message.push('.');
            }

            return Err(runtime(message));
        }

        let receiver = self
            .receiver_locator
            .get(&transport_name)
            .ok_or_else(|| not_found(&transport_name))?;
        let Some(receiver) = receiver.as_listable_receiver() else {
            return Err(runtime(format!(
                "The \"{transport_name}\" transport does not support listing or showing specific messages."
            )));
        };

        let max = int_cast(&input.get_option("max")?);
        let has_max = input.has_parameter_option(&["--max"], true);
        // `$classFilter ? … : …`
        let class_filter = class_filter
            .as_deref()
            .filter(|class| !matches!(*class, "" | "0"));
        let mut styles = SymfonyStyle::with_error_style(input, output)?;

        if stats {
            self.list_messages_per_class(
                receiver,
                styles.io(),
                has_max.then_some(max),
                class_filter,
            )?;
        } else if id.is_null() {
            self.list_messages(
                receiver,
                &transport_name,
                &mut styles,
                max,
                class_filter,
                &format_escaped(Invoked::Command(command), None),
            )?;
        } else {
            self.show_message(receiver, &string(&id), &mut styles)?;
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("transport") {
            let names: Vec<Value> = self
                .receiver_names
                .iter()
                .map(|name| Value::from(name.as_str()))
                .collect();
            suggestions.suggest_values(&names);
        }
        Ok(())
    }
}
