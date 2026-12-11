//! Port of Symfony\Component\Messenger\Command\FailedMessagesShowCommand.php:
//! `messenger:failed:show`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/FailedMessagesShowCommand.php

use std::sync::Arc;

use php_value::numeric::int_cast;
use php_value::{PhpString, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};

use super::abstract_failed_messages_command::{
    DEFAULT_TRANSPORT_OPTION, FailedMessagesBase, FailureTransports, escape, runtime, string,
};
use super::{Result, console_error};
use crate::stamp::{ErrorDetailsStamp, RedeliveryStamp};
use crate::transport::receiver::ListableReceiverInterface;
use crate::transport::serialization::php_serializer::PhpSerializer;

/// `FailedMessagesShowCommand`.
pub struct FailedMessagesShowCommand {
    base: FailedMessagesBase,
}

impl FailedMessagesShowCommand {
    /// `new FailedMessagesShowCommand($globalFailureReceiverName,
    /// $failureTransports, $phpSerializer)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        global_failure_receiver_name: Option<String>,
        failure_transports: FailureTransports,
        php_serializer: Option<Arc<PhpSerializer>>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                base: FailedMessagesBase::new(
                    global_failure_receiver_name,
                    failure_transports,
                    php_serializer,
                ),
            },
            None,
        )
    }

    /// `listMessages($receiver, $failedTransportName, $io, $errorIo, $max,
    /// $classFilter)`.
    fn list_messages(
        &self,
        receiver: &dyn ListableReceiverInterface,
        failed_transport_name: Option<&str>,
        styles: &mut StyleWithErrorStyle<'_>,
        max: i64,
        class_filter: Option<&str>,
    ) -> Result<()> {
        let envelopes = receiver.all(Some(max)).map_err(console_error)?;

        let mut rows = Vec::new();

        if let Some(class_filter) = class_filter {
            styles.error_io().comment(&[&format!(
                "Displaying only '{}' messages",
                OutputFormatter::escape(class_filter)
            )])?;
        }

        {
            let _scope = self.base.accept_php_incomplete_class();
            for envelope in &envelopes {
                let current_class_name = envelope.message_class();

                if class_filter.is_some_and(|filter| filter != current_class_name) {
                    continue;
                }

                let last_redelivery_stamp =
                    envelope.last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS);
                let last_error_details_stamp =
                    envelope.last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS);

                rows.push(Row::cells([
                    Cell::from(escape(
                        string(&FailedMessagesBase::get_message_id(envelope)).as_bytes(),
                    )),
                    Cell::from(OutputFormatter::escape(current_class_name)),
                    Cell::from(last_redelivery_stamp.map_or_else(String::new, |stamp| {
                        stamp.get_redelivered_at().format("Y-m-d H:i:s")
                    })),
                    Cell::from(last_error_details_stamp.map_or_else(String::new, |stamp| {
                        escape(stamp.get_exception_message().as_bytes())
                    })),
                ]));
            }
        }

        let rows_count = rows.len();

        if rows_count == 0 {
            styles.io().success(&["No failed messages were found."])?;

            return Ok(());
        }

        styles.io().table(
            vec![
                Cell::from("Id"),
                Cell::from("Class"),
                Cell::from("Failed at"),
                Cell::from("Error"),
            ],
            rows,
        )?;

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
            "Run <comment>messenger:failed:show {{id}} --transport={} -vv</comment> to see message details.",
            OutputFormatter::escape(failed_transport_name.unwrap_or_default())
        )])?;
        Ok(())
    }

    /// `listMessagesPerClass($receiver, $io, $max)`.
    fn list_messages_per_class(
        &self,
        receiver: &dyn ListableReceiverInterface,
        io: &mut SymfonyStyle<'_>,
        max: Option<i64>,
    ) -> Result<()> {
        let envelopes = receiver.all(max).map_err(console_error)?;

        let mut count_per_class: Vec<(String, i64)> = Vec::new();

        {
            let _scope = self.base.accept_php_incomplete_class();
            for envelope in &envelopes {
                let c = envelope.message_class();
                match count_per_class.iter_mut().find(|(class, _)| class == c) {
                    Some((_, count)) => *count += 1,
                    None => count_per_class.push((c.to_owned(), 1)),
                }
            }
        }

        if count_per_class.is_empty() {
            io.success(&["No failed messages were found."])?;

            return Ok(());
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

    /// `showMessage($receiver, $failedTransportName, $id, $io, $errorIo)`.
    fn show_message(
        &self,
        receiver: &dyn ListableReceiverInterface,
        failed_transport_name: Option<&str>,
        id: &PhpString,
        styles: &mut StyleWithErrorStyle<'_>,
    ) -> Result<()> {
        let envelope = {
            let _scope = self.base.accept_php_incomplete_class();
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

        FailedMessagesBase::display_single_message(&envelope, styles)?;

        let id = escape(id.as_bytes());
        let transport = OutputFormatter::escape(failed_transport_name.unwrap_or_default());
        styles.io().writeln_all(
            &[
                String::new(),
                format!(
                    " Run <comment>messenger:failed:retry {id} --transport={transport}</comment> to retry this message."
                ),
                format!(
                    " Run <comment>messenger:failed:remove {id} --transport={transport}</comment> to delete it."
                ),
            ],
            0,
        )
    }
}

impl CommandHandler for FailedMessagesShowCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\FailedMessagesShowCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "messenger:failed:show",
            Some("Show one or more messages from the failure transport"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "id",
                Some(OPTIONAL),
                "Specific message id to show",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "max",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Maximum number of messages to list",
                Value::Int(50),
                SuggestedValues::None,
            )?
            .add_option(
                "transport",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Use a specific failure transport",
                Value::from(DEFAULT_TRANSPORT_OPTION),
                SuggestedValues::None,
            )?
            .add_option(
                "stats",
                Shortcut::None,
                Some(VALUE_NONE),
                "Display the message count by class",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "class-filter",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Filter by a specific class name",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> shows message that are pending in the failure transport.\n",
                "\n",
                "    <info>php %command.full_name%</info>\n",
                "\n",
                "Or look at a specific message by its id:\n",
                "\n",
                "    <info>php %command.full_name% {id}</info>",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let transport_option = input.get_option("transport")?;
        let stats = input.get_option("stats")?.is_truthy();
        let has_max = input.has_parameter_option(&["--max"], true);
        let max = input.get_option("max")?;
        let id = input.get_argument("id")?;
        let class_filter = input.get_option("class-filter")?;
        let mut styles = SymfonyStyle::with_error_style(input, output)?;

        let mut failure_transport_name = match &transport_option {
            Value::Null => None,
            name => Some(string(name).to_string_lossy().into_owned()),
        };
        if failure_transport_name.as_deref() == Some(DEFAULT_TRANSPORT_OPTION) {
            self.base.print_warning_available_failure_transports(
                styles.error_io(),
                self.base.get_global_failure_receiver_name(),
            )?;
        }
        if failure_transport_name.as_deref().is_none_or(str::is_empty) {
            failure_transport_name = Some(
                self.base
                    .interactive_choose_failure_transport(styles.error_io())?,
            );
        }
        let failure_transport_name =
            if failure_transport_name.as_deref() == Some(DEFAULT_TRANSPORT_OPTION) {
                self.base
                    .get_global_failure_receiver_name()
                    .map(str::to_owned)
            } else {
                failure_transport_name
            };

        let receiver = self.base.get_receiver(failure_transport_name.as_deref())?;

        FailedMessagesBase::print_pending_messages_message(&*receiver, styles.io())?;

        let Some(receiver) = receiver.as_listable_receiver() else {
            return Err(runtime(format!(
                "The \"{}\" receiver does not support listing or showing specific messages.",
                failure_transport_name.unwrap_or_default()
            )));
        };

        if stats {
            let max = has_max.then(|| int_cast(&max));
            self.list_messages_per_class(receiver, styles.io(), max)?;
        } else if matches!(id, Value::Null) {
            let class_filter = class_filter
                .is_truthy()
                .then(|| string(&class_filter).to_string_lossy().into_owned());
            self.list_messages(
                receiver,
                failure_transport_name.as_deref(),
                &mut styles,
                int_cast(&max),
                class_filter.as_deref(),
            )?;
        } else {
            self.show_message(
                receiver,
                failure_transport_name.as_deref(),
                &string(&id),
                &mut styles,
            )?;
        }

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        self.base.complete(input, suggestions)
    }
}
