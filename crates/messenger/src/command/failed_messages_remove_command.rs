//! Port of Symfony\Component\Messenger\Command\FailedMessagesRemoveCommand.php:
//! `messenger:failed:remove`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/FailedMessagesRemoveCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_clock::PsrClockInterface;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, OPTIONAL};
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};

use super::abstract_failed_messages_command::{
    DEFAULT_TRANSPORT_OPTION, FailedMessagesBase, FailureTransports, add_filter_options, runtime,
    string,
};
use super::{Result, console_error};
use crate::transport::serialization::php_serializer::PhpSerializer;

/// `FailedMessagesRemoveCommand`.
pub struct FailedMessagesRemoveCommand {
    base: FailedMessagesBase,
}

/// `(array) $value`: the values of an array, or the value itself.
fn to_list(value: Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(array) => array.into_iter().map(|(_, value)| value.clone()).collect(),
        other => vec![other],
    }
}

impl FailedMessagesRemoveCommand {
    /// `new FailedMessagesRemoveCommand($globalFailureReceiverName,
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

    /// `removeMessagesById($ids, $failureTransportName, $io, $errorIo, $shouldForce,
    /// $shouldDisplayMessages)`.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's parameters")]
    fn remove_messages_by_id(
        &self,
        ids: &[Value],
        failure_transport_name: Option<&str>,
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
        should_display_messages: bool,
    ) -> Result<()> {
        for id in ids {
            let envelope = self
                .base
                .repository
                .find(id, failure_transport_name)
                .map_err(console_error)?;
            let id = string(id).to_string_lossy().into_owned();

            let Some(envelope) = envelope else {
                styles
                    .error_io()
                    .error(&[&format!("The message with id \"{id}\" was not found.")])?;
                continue;
            };

            if should_display_messages {
                FailedMessagesBase::display_single_message(&envelope, styles)?;
            }

            if should_force
                || styles
                    .error_io()
                    .confirm("Do you want to permanently remove this message?", false)?
            {
                self.base
                    .repository
                    .remove(&envelope, failure_transport_name)
                    .map_err(console_error)?;

                styles
                    .io()
                    .success(&[&format!("Message with id {id} removed.")])?;
            } else {
                styles
                    .error_io()
                    .note(&[&format!("Message with id {id} not removed.")])?;
            }
        }
        Ok(())
    }

    /// `removeAllMessages($failureTransportName, $io, $errorIo, $shouldForce,
    /// $shouldDisplayMessages)`.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's parameters")]
    fn remove_all_messages(
        &self,
        failure_transport_name: Option<&str>,
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
        should_display_messages: bool,
    ) -> Result<()> {
        if !should_force {
            let pending = self
                .base
                .repository
                .count(failure_transport_name)
                .map_err(console_error)?;
            let question = match pending {
                Some(pending) => {
                    format!("Do you want to permanently remove all ({pending}) messages?")
                }
                None => "Do you want to permanently remove all failed messages?".to_owned(),
            };

            if !styles.error_io().confirm(&question, false)? {
                return Ok(());
            }
        }

        let mut count = 0;
        let envelopes = self
            .base
            .repository
            .all(failure_transport_name, None, None)
            .map_err(console_error)?;
        for envelope in envelopes {
            if should_display_messages {
                FailedMessagesBase::display_single_message(&envelope, styles)?;
            }

            self.base
                .repository
                .remove(&envelope, failure_transport_name)
                .map_err(console_error)?;
            count += 1;
        }

        styles
            .error_io()
            .note(&[&format!("{count} messages were removed.")])
    }
}

impl CommandHandler for FailedMessagesRemoveCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\FailedMessagesRemoveCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "messenger:failed:remove",
            Some("Remove given messages from the failure transport"),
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
                Some(OPTIONAL | IS_ARRAY),
                "Specific message id(s) to remove",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "all",
                Shortcut::None,
                Some(VALUE_NONE),
                "Remove all failed messages from the transport",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "force",
                Shortcut::None,
                Some(VALUE_NONE),
                "Force the operation without confirmation",
                Value::Null,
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
                "show-messages",
                Shortcut::None,
                Some(VALUE_NONE),
                "Display messages before removing it (if multiple ids are given)",
                Value::Null,
                SuggestedValues::None,
            )?;
        add_filter_options(command)?
            .set_help(concat!(
                "The <info>%command.name%</info> removes given messages that are pending in the failure transport.\n",
                "\n",
                "    <info>%command.invocation% {id1} [{id2} ...]</info>\n",
                "\n",
                "The specific ids can be found via the messenger:failed:show command.\n",
                "\n",
                "You can remove all failed messages from the failure transport by using the \"--all\" option:\n",
                "\n",
                "    <info>%command.invocation% --all</info>\n",
                "\n",
                "Instead of ids, messages can be selected by class name, by failure time, or by both:\n",
                "\n",
                "    <info>%command.invocation% --class-filter='App\\Message\\SendEmail'</info>\n",
                "    <info>%command.invocation% --failed-after='-1 hour'</info>\n",
                "    <info>%command.invocation% --failed-after='2024-05-01 08:00' --failed-before='2024-05-01 09:30'</info>\n",
                "\n",
                "The \"--failed-after\" and \"--failed-before\" options accept any expression supported by\n",
                "DateTimeImmutable and both bounds are inclusive. The failure time comes from the message\n",
                "history, so messages that were never redelivered are never selected by these options.\n",
                "\n",
                "Filters cannot be combined with message ids nor with the \"--all\" option, and the number of\n",
                "matching messages is confirmed before anything is removed.",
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
        let should_force = input.get_option("force")?.is_truthy();
        let mut ids = to_list(input.get_argument("id")?);
        let should_delete_all_messages = input.get_option("all")?.is_truthy();
        let filter = self.base.get_filter(input, !ids.is_empty())?;
        let has_filters = !filter.is_empty();
        let show_messages = input.get_option("show-messages")?.is_truthy();
        let mut styles = SymfonyStyle::with_error_style(input, output)?;

        let failure_transport_name = match &transport_option {
            Value::Null => None,
            name => Some(string(name).to_string_lossy().into_owned()),
        };
        let failure_transport_name =
            if failure_transport_name.as_deref() == Some(DEFAULT_TRANSPORT_OPTION) {
                self.base
                    .get_global_failure_receiver_name()
                    .map(str::to_owned)
            } else {
                failure_transport_name
            };

        let mut ids_count = ids.len();

        if !self
            .base
            .repository
            .supports_listing(failure_transport_name.as_deref())
            .map_err(console_error)?
        {
            return Err(runtime(format!(
                "The \"{}\" receiver does not support removing specific messages.",
                failure_transport_name.unwrap_or_default()
            )));
        }

        if should_delete_all_messages && has_filters {
            return Err(runtime(
                "You cannot use the \"--all\" option together with the \"--class-filter\", \"--failed-after\" or \"--failed-before\" options.",
            ));
        }

        if has_filters {
            ids = self
                .base
                .matching_ids(failure_transport_name.as_deref(), &filter)?;
            ids_count = ids.len();

            if ids_count == 0 {
                return Err(runtime("No failed messages were found with this filter."));
            }

            if !styles.io().confirm(
                &format!(
                    "Can you confirm you want to remove {ids_count} message{}?",
                    if ids_count == 1 { "" } else { "s" }
                ),
                true,
            )? {
                return Ok(0);
            }
        }

        if !should_delete_all_messages && ids_count == 0 {
            return Err(runtime(
                "Please specify at least one message id. If you want to remove all failed messages, use the \"--all\" option.",
            ));
        } else if should_delete_all_messages && ids_count > 0 {
            return Err(runtime(
                "You cannot specify message ids when using the \"--all\" option.",
            ));
        }

        let should_display_messages = show_messages || ids_count == 1;

        if should_delete_all_messages {
            self.remove_all_messages(
                failure_transport_name.as_deref(),
                &mut styles,
                should_force,
                should_display_messages,
            )?;
        } else {
            self.remove_messages_by_id(
                &ids,
                failure_transport_name.as_deref(),
                &mut styles,
                should_force,
                should_display_messages,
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
