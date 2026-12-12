//! Port of Symfony\Component\Messenger\Command\AbstractFailedMessagesCommand.php:
//! what `messenger:failed:show`, `:remove` and `:retry` share.
//!
//! The commands hold a [`FailedMessagesBase`] (PHP's parent class).
//! `createCloner()`'s `FlattenException` caster shows the exception's
//! class, message, code, file, line, trace (a `TraceStub`) and previous
//! exception.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/AbstractFailedMessagesCommand.php

use std::sync::Arc;

use php_value::{PhpArray, PhpString, Value, ops};
use symfony_console::ConsoleError;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::dumper::Dumper;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::output::output::OUTPUT_RAW;
use symfony_console::question::question::Question;
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};
use symfony_error_handler::exception::flatten_exception::FlattenException;
use symfony_var_dumper::caster::caster::Caster;
use symfony_var_dumper::caster::trace_stub;
use symfony_var_dumper::cloner::stub::TraceOptions;
use symfony_var_dumper::{VarCloner, caster};

use super::{Result, console_error};
use crate::Envelope;
use crate::container::ServiceProviderInterface;
use crate::exception::{ExceptionClass, MessengerException};
use crate::stamp::simple::{
    MessageDecodingFailedStamp, SentToFailureTransportStamp, TransportMessageIdStamp,
};
use crate::stamp::{ErrorDetailsStamp, FlattenExceptionObject, RedeliveryStamp};
use crate::transport::receiver::ReceiverInterface;
use crate::transport::serialization::php_serializer::PhpSerializer;

/// `AbstractFailedMessagesCommand::DEFAULT_TRANSPORT_OPTION`.
pub(crate) const DEFAULT_TRANSPORT_OPTION: &str = "choose";

const MESSAGE_DECODING_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// The failure transports of a command: `ServiceProviderInterface<ReceiverInterface>`.
pub type FailureTransports = Arc<dyn ServiceProviderInterface<dyn ReceiverInterface>>;

/// `AbstractFailedMessagesCommand`'s state and methods.
pub(crate) struct FailedMessagesBase {
    global_failure_receiver_name: Option<String>,
    pub(crate) failure_transports: FailureTransports,
    php_serializer: Option<Arc<PhpSerializer>>,
}

/// `$this->phpSerializer?->acceptPhpIncompleteClass(); try { ... }
/// finally { $this->phpSerializer?->rejectPhpIncompleteClass(); }`.
pub(crate) struct IncompleteClassScope<'a>(Option<&'a PhpSerializer>);

impl Drop for IncompleteClassScope<'_> {
    fn drop(&mut self) {
        if let Some(serializer) = self.0 {
            serializer.reject_php_incomplete_class();
        }
    }
}

/// A messenger exception, as the console reports it.
pub(crate) fn error(class: ExceptionClass, message: impl Into<PhpString>) -> ConsoleError {
    console_error(MessengerException::new(class, message).into())
}

/// The console's `RuntimeException`.
pub(crate) fn runtime(message: impl Into<String>) -> ConsoleError {
    ConsoleError::Runtime(message.into())
}

/// `OutputFormatter::escape((string) $value)`.
pub(crate) fn escape(value: &[u8]) -> String {
    OutputFormatter::escape(&String::from_utf8_lossy(value))
}

/// `(string) $value`.
pub(crate) fn string(value: &Value) -> PhpString {
    ops::to_string(value).unwrap_or_default()
}

impl FailedMessagesBase {
    /// `parent::__construct($globalFailureReceiverName, $failureTransports,
    /// $phpSerializer)`.
    pub(crate) fn new(
        global_failure_receiver_name: Option<String>,
        failure_transports: FailureTransports,
        php_serializer: Option<Arc<PhpSerializer>>,
    ) -> Self {
        Self {
            global_failure_receiver_name,
            failure_transports,
            php_serializer,
        }
    }

    /// `getGlobalFailureReceiverName()`.
    pub(crate) fn get_global_failure_receiver_name(&self) -> Option<&str> {
        self.global_failure_receiver_name.as_deref()
    }

    /// Accepts `__PHP_Incomplete_Class` until the scope ends.
    pub(crate) fn accept_php_incomplete_class(&self) -> IncompleteClassScope<'_> {
        let serializer = self.php_serializer.as_deref();
        if let Some(serializer) = serializer {
            serializer.accept_php_incomplete_class();
        }
        IncompleteClassScope(serializer)
    }

    /// `getMessageId($envelope)`.
    pub(crate) fn get_message_id(envelope: &Envelope) -> Value {
        envelope
            .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
            .map_or(Value::Null, |stamp| stamp.get_id().clone())
    }

    /// `displaySingleMessage($envelope, $io, $errorIo)`.
    pub(crate) fn display_single_message(
        envelope: &Envelope,
        styles: &mut StyleWithErrorStyle<'_>,
    ) -> Result<()> {
        styles.io().title("Failed Message Details")?;

        let message_class = envelope.message_class().to_owned();
        let last_error_details_stamp =
            envelope.last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS);
        let last_message_decoding_failed = message_class == MESSAGE_DECODING_FAILED_EXCEPTION
            || envelope.last(MessageDecodingFailedStamp::CLASS).is_some();

        let mut rows = vec![Row::cells([
            Cell::from("Class"),
            Cell::from(OutputFormatter::escape(&message_class)),
        ])];

        let id = Self::get_message_id(envelope);
        if !matches!(id, Value::Null) {
            rows.push(Row::cells([
                Cell::from("Message Id"),
                Cell::from(escape(string(&id).as_bytes())),
            ]));
        }

        if let Some(sent_to_failure_transport_stamp) =
            envelope.last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        {
            let failed_at = envelope
                .last_of::<RedeliveryStamp>(RedeliveryStamp::CLASS)
                .map_or_else(String::new, |stamp| {
                    stamp.get_redelivered_at().format("Y-m-d H:i:s")
                });
            let error = last_error_details_stamp
                .as_ref()
                .map_or_else(String::new, |stamp| {
                    escape(stamp.get_exception_message().as_bytes())
                });
            let code = last_error_details_stamp
                .as_ref()
                .map_or_else(String::new, |stamp| {
                    escape(string(stamp.get_exception_code()).as_bytes())
                });
            let class = last_error_details_stamp.as_ref().map_or_else(
                || "(unknown)".to_owned(),
                |stamp| OutputFormatter::escape(stamp.get_exception_class()),
            );
            for (label, value) in [
                ("Failed at", failed_at),
                ("Error", error),
                ("Error Code", code),
                ("Error Class", class),
                (
                    "Transport",
                    OutputFormatter::escape(
                        sent_to_failure_transport_stamp.get_original_receiver_name(),
                    ),
                ),
            ] {
                rows.push(Row::cells([Cell::from(label), Cell::from(value)]));
            }
        } else {
            styles.error_io().warning(&[
                "Message does not appear to have been sent to this transport after failing",
            ])?;
        }

        styles.io().table(Vec::new(), rows)?;

        styles.io().writeln_all(&[" Message history:"], 0)?;
        for redelivery_stamp in envelope.all_of(RedeliveryStamp::CLASS) {
            let Some(redelivery_stamp) = (&**redelivery_stamp as &dyn php_value::PhpObject)
                .downcast_ref::<RedeliveryStamp>()
            else {
                continue;
            };
            styles.io().writeln_all(
                &[format!(
                    "  * Message failed at <info>{}</info> and was redelivered",
                    redelivery_stamp.get_redelivered_at().format("Y-m-d H:i:s")
                )],
                0,
            )?;
        }
        styles.io().new_line(1)?;

        Self::display_message_details(
            envelope,
            last_error_details_stamp.as_ref(),
            last_message_decoding_failed,
            styles,
        )
    }

    /// The end of `displaySingleMessage()`: the dumps with `-vv`, a hint
    /// otherwise.
    fn display_message_details(
        envelope: &Envelope,
        last_error_details_stamp: Option<&ErrorDetailsStamp>,
        last_message_decoding_failed: bool,
        styles: &mut StyleWithErrorStyle<'_>,
    ) -> Result<()> {
        if styles.io().output().is_very_verbose() {
            styles.io().title("Message:")?;
            if last_message_decoding_failed {
                styles.error_io().error(&[
                    "The message could not be decoded. See below an APPROXIMATIVE representation of the class.",
                ])?;
            }
            let mut dump = Dumper::with_cloner(styles.io().output(), create_cloner());
            let message = dump.dump(&Value::Object(envelope.get_message().clone()));
            styles.io().writeln_all(&[message], OUTPUT_RAW)?;
            styles.io().title("Exception:")?;
            let flatten_exception =
                last_error_details_stamp.and_then(ErrorDetailsStamp::get_flatten_exception_arc);
            let exception = flatten_exception.map_or_else(
                || "(no data)".to_owned(),
                |exception| dump.dump(&FlattenExceptionObject::value(&exception)),
            );
            styles.io().writeln_all(&[exception], OUTPUT_RAW)?;
        } else {
            if last_message_decoding_failed {
                styles
                    .error_io()
                    .error(&["The message could not be decoded."])?;
            }
            styles.io().writeln_all(
                &[" Re-run command with <info>-vv</info> to see more message & error details."],
                0,
            )?;
        }
        Ok(())
    }

    /// `printPendingMessagesMessage($receiver, $io)`.
    pub(crate) fn print_pending_messages_message(
        receiver: &dyn ReceiverInterface,
        io: &mut SymfonyStyle<'_>,
    ) -> Result<()> {
        if let Some(receiver) = receiver.as_message_count_aware() {
            if receiver.get_message_count().map_err(console_error)? == 1 {
                io.writeln_all(
                    &["There is <info>1</info> message pending in the failure transport."],
                    0,
                )?;
            } else {
                let count = receiver.get_message_count().map_err(console_error)?;
                io.writeln_all(
                    &[format!(
                        "There are <info>{count}</info> messages pending in the failure transport."
                    )],
                    0,
                )?;
            }
        }
        Ok(())
    }

    fn provided_services(&self) -> String {
        self.failure_transports
            .get_provided_services()
            .join("\", \"")
    }

    /// `getReceiver($name)`.
    pub(crate) fn get_receiver(&self, name: Option<&str>) -> Result<Arc<dyn ReceiverInterface>> {
        let Some(name) = name.or(self.global_failure_receiver_name.as_deref()) else {
            return Err(error(
                ExceptionClass::InvalidArgument,
                format!(
                    "No default failure transport is defined. Available transports are: \"{}\".",
                    self.provided_services()
                ),
            ));
        };

        if !self.failure_transports.has(name) {
            return Err(error(
                ExceptionClass::InvalidArgument,
                format!(
                    "The \"{name}\" failure transport was not found. Available transports are: \"{}\".",
                    self.provided_services()
                ),
            ));
        }

        self.failure_transports
            .get(name)
            .ok_or_else(|| super::not_found(name))
    }

    /// `printWarningAvailableFailureTransports($io, $failureTransportName)`.
    pub(crate) fn print_warning_available_failure_transports(
        &self,
        io: &mut SymfonyStyle<'_>,
        failure_transport_name: Option<&str>,
    ) -> Result<()> {
        let failure_transports = self.failure_transports.get_provided_services();
        if failure_transports.len() > 1 {
            let available: Vec<String> = failure_transports
                .iter()
                .map(|name| OutputFormatter::escape(name))
                .collect();
            io.writeln_all(
                &[
                    format!(
                        "> Loading messages from the <info>global</info> failure transport <info>{}</info>.",
                        OutputFormatter::escape(failure_transport_name.unwrap_or_default())
                    ),
                    "> To use a different failure transport, pass <info>--transport=</info>."
                        .to_owned(),
                    format!(
                        "> Available failure transports are: <info>{}</info>",
                        available.join(", ")
                    ),
                    "\n".to_owned(),
                ],
                0,
            )?;
        }
        Ok(())
    }

    /// `interactiveChooseFailureTransport($io)`.
    pub(crate) fn interactive_choose_failure_transport(
        &self,
        io: &mut SymfonyStyle<'_>,
    ) -> Result<String> {
        let failed_transports = self.failure_transports.get_provided_services();
        let mut question = Question::choice(
            "Select failed transport:",
            PhpArray::list(failed_transports.into_iter().map(Value::from)),
            Value::Int(0),
        )?;
        question.set_multiselect(false);

        let answer = io.ask_question(&question)?;
        Ok(string(&answer).to_string_lossy().into_owned())
    }

    /// `complete($input, $suggestions)`.
    pub(crate) fn complete(
        &self,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("transport") {
            let names: Vec<Value> = self
                .failure_transports
                .get_provided_services()
                .into_iter()
                .map(Value::from)
                .collect();
            suggestions.suggest_values(&names);

            return Ok(());
        }

        if input.must_suggest_argument_values_for("id") {
            let transport = input.input().get_option("transport")?;
            let transport = string(&transport).to_string_lossy().into_owned();
            let transport = if transport == DEFAULT_TRANSPORT_OPTION {
                self.get_global_failure_receiver_name().map(str::to_owned)
            } else {
                Some(transport)
            };
            let receiver = self.get_receiver(transport.as_deref())?;

            let Some(receiver) = receiver.as_listable_receiver() else {
                return Ok(());
            };

            let ids: Vec<Value> = receiver
                .all(Some(50))
                .map_err(console_error)?
                .iter()
                .map(Self::get_message_id)
                .collect();
            suggestions.suggest_values(&ids);
        }
        Ok(())
    }
}

/// `createCloner()`: a `VarCloner` with the `FlattenException` caster.
fn create_cloner() -> VarCloner {
    let mut cloner = VarCloner::new(None);
    cloner.add_casters([(
        FlattenException::CLASS.to_owned(),
        caster(|object, _a, stub, _nested, _filter| {
            let Some(flatten_exception) = object
                .as_object()
                .and_then(|object| object.downcast_ref::<FlattenExceptionObject>())
                .map(|object| Arc::clone(&object.0))
            else {
                return Ok(PhpArray::new());
            };
            stub.class = Value::from(flatten_exception.get_class());

            let virtual_key = |name: &str| format!("{}{name}", Caster::PREFIX_VIRTUAL);
            let mut a = PhpArray::new();
            a.insert(
                virtual_key("message"),
                Value::String(flatten_exception.get_message().clone()),
            );
            a.insert(virtual_key("code"), flatten_exception.get_code().clone());
            a.insert(
                virtual_key("file"),
                Value::String(flatten_exception.get_file().clone()),
            );
            a.insert(
                virtual_key("line"),
                Value::Int(flatten_exception.get_line()),
            );
            a.insert(
                virtual_key("trace"),
                trace_stub::new(
                    PhpArray::list(
                        flatten_exception
                            .get_trace()
                            .iter()
                            .cloned()
                            .map(Value::Array),
                    ),
                    TraceOptions::default(),
                )
                .to_value(),
            );
            a.insert(
                virtual_key("previous"),
                flatten_exception
                    .get_previous()
                    .map_or(Value::Null, FlattenExceptionObject::value),
            );
            Ok(a)
        }),
    )]);
    cloner
}
