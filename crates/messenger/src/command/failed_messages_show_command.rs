//! Port of Symfony\Component\Messenger\Command\FailedMessagesShowCommand.php:
//! `messenger:failed:show`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/FailedMessagesShowCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_clock::PsrClockInterface;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::OPTIONAL;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};

use super::abstract_failed_messages_command::{
    DEFAULT_TRANSPORT_OPTION, FailedMessagesBase, FailureTransports, add_filter_options, escape,
    runtime, string,
};
use super::{Result, console_error};
use crate::failure::{FailedMessageFilter, FailedMessageRepository};
use crate::stamp::{ErrorDetailsStamp, RedeliveryStamp};
use crate::transport::serialization::php_serializer::PhpSerializer;

/// `(bool) $string`.
fn is_truthy(string: &str) -> bool {
    !matches!(string, "" | "0")
}

/// `FailedMessagesShowCommand`.
pub struct FailedMessagesShowCommand {
    base: FailedMessagesBase,
}

impl FailedMessagesShowCommand {
    /// `new FailedMessagesShowCommand($globalFailureReceiverName,
    /// $failureTransports, $phpSerializer, $clock)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        global_failure_receiver_name: Option<String>,
        failure_transports: FailureTransports,
        php_serializer: Option<Arc<PhpSerializer>>,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                base: FailedMessagesBase::new(
                    global_failure_receiver_name,
                    failure_transports,
                    php_serializer,
                    clock,
                ),
            },
            None,
        )
    }

    /// `listMessages($failedTransportName, $io, $errorIo, $max, $filter)`:
    /// `invocation` is how to run this command.
    fn list_messages(
        &self,
        failed_transport_name: Option<&str>,
        styles: &mut StyleWithErrorStyle<'_>,
        max: i64,
        filter: &FailedMessageFilter,
        invocation: &str,
    ) -> Result<()> {
        let mut rows = Vec::new();

        if let Some(class) = filter.class.as_deref().filter(|class| is_truthy(class)) {
            styles.error_io().comment(&[&format!(
                "Displaying only '{}' messages",
                OutputFormatter::escape(class)
            )])?;
        }
        for (date, when) in [
            (&filter.failed_after, "after"),
            (&filter.failed_before, "before"),
        ] {
            if let Some(date) = date {
                styles.error_io().comment(&[&format!(
                    "Displaying only messages that failed {when} {}",
                    date.format("Y-m-d H:i:s")
                )])?;
            }
        }

        let envelopes = self
            .base
            .repository
            .all(failed_transport_name, Some(filter), Some(max))
            .map_err(console_error)?;
        for envelope in &envelopes {
            let last_redelivery_stamp = envelope.last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS);
            let last_error_details_stamp =
                envelope.last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS);

            rows.push(Row::cells([
                Cell::from(escape(
                    string(&FailedMessageRepository::get_message_id(envelope)).as_bytes(),
                )),
                Cell::from(OutputFormatter::escape(envelope.message_class())),
                Cell::from(last_redelivery_stamp.map_or_else(String::new, |stamp| {
                    stamp.get_redelivered_at().format("Y-m-d H:i:s")
                })),
                Cell::from(last_error_details_stamp.map_or_else(String::new, |stamp| {
                    escape(stamp.get_exception_message().as_bytes())
                })),
            ]));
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
        } else if !filter.is_empty() {
            styles
                .error_io()
                .comment(&[&format!("Showing {rows_count} message(s).")])?;
        }

        styles.error_io().comment(&[&format!(
            "Run <comment>{invocation} {{id}} --transport={} -vv</comment> to see message details.",
            OutputFormatter::escape(failed_transport_name.unwrap_or_default())
        )])?;
        Ok(())
    }

    /// `listMessagesPerClass($failedTransportName, $io, $max, $filter)`.
    fn list_messages_per_class(
        &self,
        failed_transport_name: Option<&str>,
        io: &mut SymfonyStyle<'_>,
        max: Option<i64>,
        filter: &FailedMessageFilter,
    ) -> Result<()> {
        let mut count_per_class: Vec<(String, i64)> = Vec::new();

        let envelopes = self
            .base
            .repository
            .all(failed_transport_name, Some(filter), max)
            .map_err(console_error)?;
        for envelope in &envelopes {
            let c = envelope.message_class();
            match count_per_class.iter_mut().find(|(class, _)| class == c) {
                Some((_, count)) => *count += 1,
                None => count_per_class.push((c.to_owned(), 1)),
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

    /// `showMessage($failedTransportName, $id, $io, $errorIo)`.
    fn show_message(
        &self,
        failed_transport_name: Option<&str>,
        id: &PhpString,
        styles: &mut StyleWithErrorStyle<'_>,
    ) -> Result<()> {
        let envelope = self
            .base
            .repository
            .find(&Value::String(id.clone()), failed_transport_name)
            .map_err(console_error)?;
        let Some(envelope) = envelope else {
            return Err(runtime(format!(
                "The message \"{}\" was not found.",
                id.to_string_lossy()
            )));
        };

        FailedMessagesBase::display_single_message(&envelope, styles)?;

        let id = escape(id.as_bytes());
        let transport = OutputFormatter::escape(failed_transport_name.unwrap_or_default());
        let retry = format_escaped(Invoked::Name("messenger:failed:retry"), None);
        let remove = format_escaped(Invoked::Name("messenger:failed:remove"), None);
        styles.io().writeln_all(
            &[
                String::new(),
                format!(
                    " Run <comment>{retry} {id} --transport={transport}</comment> to retry this message."
                ),
                format!(
                    " Run <comment>{remove} {id} --transport={transport}</comment> to delete it."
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
            )?;
        add_filter_options(command)?
            .set_help(concat!(
                "The <info>%command.name%</info> shows message that are pending in the failure transport.\n",
                "\n",
                "    <info>%command.invocation%</info>\n",
                "\n",
                "Or look at a specific message by its id:\n",
                "\n",
                "    <info>%command.invocation% {id}</info>\n",
                "\n",
                "The listing can be narrowed down by class name, by failure time, or by both:\n",
                "\n",
                "    <info>%command.invocation% --class-filter='App\\Message\\SendEmail'</info>\n",
                "    <info>%command.invocation% --failed-after='-1 hour'</info>\n",
                "    <info>%command.invocation% --failed-after='2024-05-01 08:00' --failed-before='2024-05-01 09:30'</info>\n",
                "\n",
                "The \"--failed-after\" and \"--failed-before\" options accept any expression supported by\n",
                "DateTimeImmutable and both bounds are inclusive. The failure time is the one shown in the\n",
                "\"Failed at\" column, so messages that were never redelivered are never selected by these\n",
                "options. Filters cannot be combined with a message id and they also narrow down \"--stats\".",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let transport_option = input.get_option("transport")?;
        let stats = input.get_option("stats")?.is_truthy();
        let has_max = input.has_parameter_option(&["--max"], true);
        let max = input.get_option("max")?;
        let id = input.get_argument("id")?;
        let filter = self.base.get_filter(input, !matches!(id, Value::Null))?;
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

        self.base
            .print_pending_messages_message(failure_transport_name.as_deref(), styles.io())?;

        if !self
            .base
            .repository
            .supports_listing(failure_transport_name.as_deref())
            .map_err(console_error)?
        {
            return Err(runtime(format!(
                "The \"{}\" receiver does not support listing or showing specific messages.",
                failure_transport_name.unwrap_or_default()
            )));
        }

        if stats {
            let max = has_max.then(|| int_cast(&max));
            self.list_messages_per_class(
                failure_transport_name.as_deref(),
                styles.io(),
                max,
                &filter,
            )?;
        } else if matches!(id, Value::Null) {
            self.list_messages(
                failure_transport_name.as_deref(),
                &mut styles,
                int_cast(&max),
                &filter,
                &format_escaped(Invoked::Command(command), None),
            )?;
        } else {
            self.show_message(failure_transport_name.as_deref(), &string(&id), &mut styles)?;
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
