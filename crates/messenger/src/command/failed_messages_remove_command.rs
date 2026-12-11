//! Port of Symfony\Component\Messenger\Command\FailedMessagesRemoveCommand.php:
//! `messenger:failed:remove`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/FailedMessagesRemoveCommand.php

use std::sync::Arc;

use php_value::Value;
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
    DEFAULT_TRANSPORT_OPTION, FailedMessagesBase, FailureTransports, runtime, string,
};
use super::{Result, console_error};
use crate::transport::receiver::ListableReceiverInterface;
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

    /// `removeMessagesById($ids, $receiver, $io, $errorIo, $shouldForce,
    /// $shouldDisplayMessages)`.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's parameters")]
    fn remove_messages_by_id(
        &self,
        ids: &[Value],
        receiver: &dyn ListableReceiverInterface,
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
        should_display_messages: bool,
    ) -> Result<()> {
        for id in ids {
            let envelope = {
                let _scope = self.base.accept_php_incomplete_class();
                receiver.find(id).map_err(console_error)?
            };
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
                receiver.reject(&envelope).map_err(console_error)?;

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

    /// `getMessageIdsByClassFilter($classFilter, $receiver)`.
    fn get_message_ids_by_class_filter(
        &self,
        class_filter: &str,
        receiver: &dyn ListableReceiverInterface,
    ) -> Result<Vec<Value>> {
        let _scope = self.base.accept_php_incomplete_class();
        Ok(receiver
            .all(None)
            .map_err(console_error)?
            .iter()
            .filter(|envelope| envelope.message_class() == class_filter)
            .map(FailedMessagesBase::get_message_id)
            .collect())
    }

    /// `removeAllMessages($receiver, $io, $errorIo, $shouldForce,
    /// $shouldDisplayMessages)`.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's parameters")]
    fn remove_all_messages(
        receiver: &dyn ListableReceiverInterface,
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
        should_display_messages: bool,
    ) -> Result<()> {
        if !should_force {
            let question = match receiver.as_message_count_aware() {
                Some(receiver) => format!(
                    "Do you want to permanently remove all ({}) messages?",
                    receiver.get_message_count().map_err(console_error)?
                ),
                None => "Do you want to permanently remove all failed messages?".to_owned(),
            };

            if !styles.error_io().confirm(&question, false)? {
                return Ok(());
            }
        }

        let mut count = 0;
        for envelope in receiver.all(None).map_err(console_error)? {
            if should_display_messages {
                FailedMessagesBase::display_single_message(&envelope, styles)?;
            }

            receiver.reject(&envelope).map_err(console_error)?;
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
                "The <info>%command.name%</info> removes given messages that are pending in the failure transport.\n",
                "\n",
                "    <info>php %command.full_name% {id1} [{id2} ...]</info>\n",
                "\n",
                "The specific ids can be found via the messenger:failed:show command.\n",
                "\n",
                "You can remove all failed messages from the failure transport by using the \"--all\" option:\n",
                "\n",
                "    <info>php %command.full_name% --all</info>",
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
        let class_filter = input.get_option("class-filter")?;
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

        let receiver = self.base.get_receiver(failure_transport_name.as_deref())?;

        let mut ids_count = ids.len();

        let Some(receiver) = receiver.as_listable_receiver() else {
            return Err(runtime(format!(
                "The \"{}\" receiver does not support removing specific messages.",
                failure_transport_name.unwrap_or_default()
            )));
        };

        if ids_count == 0 && !matches!(class_filter, Value::Null) {
            let class_filter = string(&class_filter).to_string_lossy().into_owned();
            ids = self.get_message_ids_by_class_filter(&class_filter, receiver)?;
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
            Self::remove_all_messages(
                receiver,
                &mut styles,
                should_force,
                should_display_messages,
            )?;
        } else {
            self.remove_messages_by_id(
                &ids,
                receiver,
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
