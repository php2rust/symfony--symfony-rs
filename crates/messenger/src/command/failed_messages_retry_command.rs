//! Port of Symfony\Component\Messenger\Command\FailedMessagesRetryCommand.php:
//! `messenger:failed:retry`.
//!
//! PHP's `WorkerMessageReceivedEvent` listener writes to the command's
//! output and asks what to do while the worker runs. Here the worker
//! runs on a scoped thread and its listener sends each received envelope
//! to the command's thread, which shows it, asks, and sends the choice
//! back; the worker waits for the answer, as PHP's single thread does.
//!
//! The console has no signal registry: [`FailedMessagesRetryCommand::handle_signal`]
//! and [`FailedMessagesRetryCommand::get_subscribed_signals`] are what an
//! application calls (`SignalableCommandInterface`), and `--keepalive`
//! keeps the alarm interval in the command instead of in the
//! application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/FailedMessagesRetryCommand.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use php_value::numeric::int_cast;
use php_value::{PhpArray, Value};
use psr_log::{LoggerInterface, context};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::IS_ARRAY;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};
use symfony_event_dispatcher::{EventDispatcherInterface, Listener};
use symfony_event_dispatcher_contracts::EventDispatcherInterface as ContractsEventDispatcher;

use super::abstract_failed_messages_command::{
    DEFAULT_TRANSPORT_OPTION, FailedMessagesBase, FailureTransports, runtime, string,
};
use super::{Result, console_error};
use crate::Envelope;
use crate::event::{WorkerMessageReceivedEvent, WorkerMessageSkipEvent};
use crate::event_listener::StopWorkerOnMessageLimitListener;
use crate::exception::{ThrowableError, thrown};
use crate::message_bus::MessageBusInterface;
use crate::stamp::SentToFailureTransportStamp;
use crate::transport::receiver::{Receiver, SingleMessageReceiver};
use crate::transport::serialization::php_serializer::PhpSerializer;
use crate::worker::{RunOptions, Worker, WorkerOptions};

/// `SIGINT`.
pub const SIGINT: i64 = 2;
/// `SIGQUIT`.
pub const SIGQUIT: i64 = 3;
/// `SIGALRM`.
pub const SIGALRM: i64 = 14;
/// `SIGTERM`.
pub const SIGTERM: i64 = 15;

const DEFAULT_KEEPALIVE_INTERVAL: i64 = 5;

/// The `BadMethodCallException` of an immutable dispatcher.
fn dispatcher_error(error: impl std::fmt::Display) -> ConsoleError {
    ConsoleError::Other {
        class: "BadMethodCallException".to_owned(),
        message: error.to_string(),
    }
}

/// The answer of `Please select an action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Retry,
    Delete,
    Skip,
}

/// What the worker's thread sends to the command's thread.
enum Request {
    /// A received envelope: show it, ask, and answer.
    Ask(Envelope, Sender<Option<Choice>>),
    /// The worker stopped.
    Done(crate::exception::Result<()>),
}

/// The state that `handleSignal()` shares with a running command.
#[derive(Default)]
struct State {
    should_stop: AtomicBool,
    force_exit: AtomicBool,
    worker: Mutex<Option<Worker>>,
    /// The application's alarm interval (`--keepalive`).
    alarm_interval: Mutex<Option<i64>>,
}

/// `FailedMessagesRetryCommand`.
pub struct FailedMessagesRetryCommand {
    base: FailedMessagesBase,
    message_bus: Arc<dyn MessageBusInterface>,
    event_dispatcher: Arc<dyn EventDispatcherInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
    signals: Option<Vec<i64>>,
    state: Arc<State>,
}

/// The constructor's optional arguments.
#[derive(Default)]
pub struct RetryOptions {
    pub logger: Option<Arc<dyn LoggerInterface>>,
    pub php_serializer: Option<Arc<PhpSerializer>>,
    pub signals: Option<Vec<i64>>,
}

impl FailedMessagesRetryCommand {
    /// `new FailedMessagesRetryCommand($globalReceiverName,
    /// $failureTransports, $messageBus, $eventDispatcher, $logger,
    /// $phpSerializer, $signals)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        global_receiver_name: Option<String>,
        failure_transports: FailureTransports,
        message_bus: Arc<dyn MessageBusInterface>,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
        options: RetryOptions,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                base: FailedMessagesBase::new(
                    global_receiver_name,
                    failure_transports,
                    options.php_serializer,
                ),
                message_bus,
                event_dispatcher,
                logger: options.logger,
                signals: options.signals,
                state: Arc::default(),
            },
            None,
        )
    }

    /// `getSubscribedSignals()`.
    pub fn get_subscribed_signals(&self) -> Vec<i64> {
        self.signals
            .clone()
            .unwrap_or_else(|| vec![SIGTERM, SIGINT, SIGQUIT, SIGALRM])
    }

    /// `handleSignal($signal, $previousExitCode)`: the exit code, or
    /// `None` for `false`.
    ///
    /// # Errors
    ///
    /// What the worker's keepalive throws.
    pub fn handle_signal(&self, signal: i64) -> Result<Option<i64>> {
        let worker = self
            .state
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(worker) = worker else {
            if signal != SIGALRM {
                self.state.should_stop.store(true, Ordering::SeqCst);
            }

            return Ok(None);
        };

        let transport_names = || {
            Value::Array(PhpArray::list(
                worker
                    .get_metadata()
                    .get_transport_names()
                    .iter()
                    .map(|name| Value::from(name.as_str())),
            ))
        };

        if signal == SIGALRM {
            if let Some(logger) = &self.logger {
                logger.info(
                    "Sending keepalive request.",
                    context([("transport_names", transport_names())]),
                );
            }

            let interval = *self
                .state
                .alarm_interval
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            worker.keepalive(interval).map_err(console_error)?;

            return Ok(None);
        }

        if let Some(logger) = &self.logger {
            logger.info(
                "Received signal {signal}.",
                context([
                    ("signal", Value::Int(signal)),
                    ("transport_names", transport_names()),
                ]),
            );
        }

        worker.stop();
        self.state.should_stop.store(true, Ordering::SeqCst);

        Ok(self.state.force_exit.load(Ordering::SeqCst).then_some(0))
    }

    fn should_stop(&self) -> bool {
        self.state.should_stop.load(Ordering::SeqCst)
    }

    /// `runInteractive($failureTransportName, $io, $errorIo, $shouldForce)`.
    fn run_interactive(
        &self,
        failure_transport_name: Option<&str>,
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
    ) -> Result<()> {
        let name = failure_transport_name.unwrap_or_default();
        let receiver = self
            .base
            .failure_transports
            .get(name)
            .ok_or_else(|| super::not_found(name))?;
        let mut count = 0;
        if let Some(listable) = receiver.as_listable_receiver() {
            // for listable receivers, find the messages one-by-one
            // this avoids using get(), which for some less-robust
            // transports (like Doctrine), will cause the message
            // to be temporarily "acked", even if the user aborts
            // handling the message
            while !self.should_stop() {
                let envelopes = {
                    let _scope = self.base.accept_php_incomplete_class();
                    listable.all(Some(1)).map_err(console_error)?
                };
                count += envelopes.len();

                // break the loop if all messages are consumed
                if envelopes.is_empty() {
                    break;
                }

                self.retry_specific_envelopes(
                    envelopes,
                    failure_transport_name,
                    styles,
                    should_force,
                )?;
            }
        } else {
            // get() and ask messages one-by-one
            count = self.run_worker(name, receiver, styles, should_force)?;
        }

        // avoid success message if nothing was processed
        if 1 <= count && !self.should_stop() {
            styles
                .io()
                .success(&["All failed messages have been handled or removed!"])?;
        }
        Ok(())
    }

    /// `runWorker($failureTransportName, $receiver, $io, $errorIo,
    /// $shouldForce)`: the number of messages received.
    fn run_worker(
        &self,
        failure_transport_name: &str,
        receiver: Receiver,
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
    ) -> Result<usize> {
        let count = Arc::new(AtomicUsize::new(0));
        let (requests, asked) = mpsc::channel::<Request>();

        let listener = {
            let count = Arc::clone(&count);
            let requests = Mutex::new(requests.clone());
            let receiver = Arc::clone(&receiver);
            let failure_transport_name = failure_transport_name.to_owned();
            Listener::closure(move |event, _, dispatcher| {
                let Some(event) = event.downcast_mut::<WorkerMessageReceivedEvent>() else {
                    return Ok(());
                };
                count.fetch_add(1, Ordering::SeqCst);
                let envelope = event.get_envelope().clone();

                let (answer, answered) = mpsc::channel();
                let sent = requests
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .send(Request::Ask(envelope.clone(), answer));
                // no answer: the command's thread threw, and reports its own
                // exception; this one only ends the worker's run
                let choice = sent.ok().and_then(|()| answered.recv().ok()).flatten();
                let Some(choice) = choice else {
                    return Err(Box::new(ThrowableError(thrown(
                        "Exception",
                        "The command threw while asking.",
                    ))));
                };

                if choice == Choice::Retry {
                    return Ok(());
                }

                if choice == Choice::Skip {
                    let receiver_name = envelope
                        .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
                        .map_or_else(
                            || failure_transport_name.clone(),
                            |stamp| stamp.get_original_receiver_name().to_owned(),
                        );
                    dispatcher.dispatch(
                        &mut WorkerMessageSkipEvent::new(envelope.clone(), receiver_name),
                        None,
                    )?;
                }

                event.should_handle(Some(false));
                receiver
                    .reject(&envelope)
                    .map_err(|e| Box::new(ThrowableError(e)) as _)
            })
        };
        self.event_dispatcher
            .add_listener(WorkerMessageReceivedEvent::CLASS, listener.clone(), 0)
            .map_err(dispatcher_error)?;

        let contracts_dispatcher: Arc<dyn ContractsEventDispatcher> = self.event_dispatcher.clone();
        let worker = Worker::new(
            vec![(failure_transport_name.to_owned(), receiver)],
            Arc::clone(&self.message_bus),
            WorkerOptions {
                event_dispatcher: Some(contracts_dispatcher),
                logger: self.logger.clone(),
                ..WorkerOptions::default()
            },
        );
        *self
            .state
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(worker.clone());
        if self.should_stop() {
            worker.stop();
        }

        let result = std::thread::scope(|scope| {
            let done = requests.clone();
            scope.spawn(move || {
                let result = worker.run(&RunOptions::default());
                let _ = done.send(Request::Done(result));
            });
            drop(requests);
            self.answer(&asked, styles, should_force)
        });

        *self
            .state
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        self.event_dispatcher
            .remove_listener(WorkerMessageReceivedEvent::CLASS, &listener)
            .map_err(dispatcher_error)?;

        result?;
        Ok(count.load(Ordering::SeqCst))
    }

    /// The listener's work on the command's thread: shows each received
    /// envelope and answers with the action, until the worker stops.
    fn answer(
        &self,
        asked: &mpsc::Receiver<Request>,
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
    ) -> Result<()> {
        while let Ok(request) = asked.recv() {
            match request {
                Request::Ask(envelope, answer) => {
                    FailedMessagesBase::display_single_message(&envelope, styles)?;

                    self.state.force_exit.store(true, Ordering::SeqCst);
                    let choice = if should_force {
                        Ok(Choice::Retry)
                    } else {
                        Self::choose(styles)
                    };
                    self.state.force_exit.store(false, Ordering::SeqCst);

                    let _ = answer.send(choice.as_ref().ok().copied());
                    choice?;
                }
                Request::Done(result) => return result.map_err(console_error),
            }
        }
        Ok(())
    }

    /// `$errorIo->choice('Please select an action', ['retry', 'delete',
    /// 'skip'], 'retry')`.
    fn choose(styles: &mut StyleWithErrorStyle<'_>) -> Result<Choice> {
        let choice = styles.error_io().choice(
            "Please select an action",
            PhpArray::list(["retry", "delete", "skip"].map(Value::from)),
            Value::from("retry"),
            false,
        )?;
        Ok(match string(&choice).as_bytes() {
            b"retry" => Choice::Retry,
            b"skip" => Choice::Skip,
            _ => Choice::Delete,
        })
    }

    /// `retrySpecificIds($failureTransportName, $ids, $io, $errorIo,
    /// $shouldForce)`.
    fn retry_specific_ids(
        &self,
        failure_transport_name: Option<&str>,
        ids: &[Value],
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
    ) -> Result<()> {
        let receiver = self.base.get_receiver(failure_transport_name)?;

        let Some(listable) = receiver.as_listable_receiver() else {
            return Err(runtime(format!(
                "The \"{}\" receiver does not support retrying messages by id.",
                failure_transport_name.unwrap_or_default()
            )));
        };

        for id in ids {
            let envelope = {
                let _scope = self.base.accept_php_incomplete_class();
                listable.find(id).map_err(console_error)?
            };
            let Some(envelope) = envelope else {
                return Err(runtime(format!(
                    "The message \"{}\" was not found.",
                    string(id).to_string_lossy()
                )));
            };

            let single_receiver: Receiver =
                Arc::new(SingleMessageReceiver::new(Arc::clone(&receiver), envelope));
            self.run_worker(
                failure_transport_name.unwrap_or_default(),
                single_receiver,
                styles,
                should_force,
            )?;

            if self.should_stop() {
                break;
            }
        }
        Ok(())
    }

    /// `retrySpecificEnvelopes($envelopes, $failureTransportName, $io,
    /// $errorIo, $shouldForce)`.
    fn retry_specific_envelopes(
        &self,
        envelopes: Vec<Envelope>,
        failure_transport_name: Option<&str>,
        styles: &mut StyleWithErrorStyle<'_>,
        should_force: bool,
    ) -> Result<()> {
        let receiver = self.base.get_receiver(failure_transport_name)?;

        for envelope in envelopes {
            let single_receiver: Receiver =
                Arc::new(SingleMessageReceiver::new(Arc::clone(&receiver), envelope));
            self.run_worker(
                failure_transport_name.unwrap_or_default(),
                single_receiver,
                styles,
                should_force,
            )?;

            if self.should_stop() {
                break;
            }
        }
        Ok(())
    }
}

impl CommandHandler for FailedMessagesRetryCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\FailedMessagesRetryCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "messenger:failed:retry",
            Some("Retry one or more messages from the failure transport"),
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
                Some(IS_ARRAY),
                "Specific message id(s) to retry",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "force",
                Shortcut::None,
                Some(VALUE_NONE),
                "Force action without confirmation",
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
                "keepalive",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Whether to use the transport's keepalive mechanism if implemented",
                Value::Int(DEFAULT_KEEPALIVE_INTERVAL),
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> retries message in the failure transport.\n",
                "\n",
                "    <info>php %command.full_name%</info>\n",
                "\n",
                "The command will interactively ask if each message should be retried,\n",
                "discarded or skipped.\n",
                "\n",
                "Some transports support retrying a specific message id, which comes\n",
                "from the <info>messenger:failed:show</info> command.\n",
                "\n",
                "    <info>php %command.full_name% {id}</info>\n",
                "\n",
                "Or pass multiple ids at once to process multiple messages:\n",
                "\n",
                "<info>php %command.full_name% {id1} {id2} {id3}</info>\n",
            ));
        Ok(())
    }

    fn initialize(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        _output: &mut dyn OutputInterface,
    ) -> Result<()> {
        if input.has_parameter_option(&["--keepalive"], false) {
            let interval = match input.get_option("keepalive")? {
                Value::Null => DEFAULT_KEEPALIVE_INTERVAL,
                value => int_cast(&value),
            };
            *self
                .state
                .alarm_interval
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(interval);
        }
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        self.event_dispatcher
            .add_subscriber(Arc::new(
                StopWorkerOnMessageLimitListener::new(1, None).map_err(console_error)?,
            ))
            .map_err(dispatcher_error)?;

        let very_verbose = output.is_very_verbose();
        let transport_option = input.get_option("transport")?;
        let should_force = input.get_option("force")?.is_truthy();
        let ids: Vec<Value> = match input.get_argument("id")? {
            Value::Array(ids) => ids.iter().map(|(_, id)| id.clone()).collect(),
            Value::Null => Vec::new(),
            id => vec![id],
        };
        let interactive = input.is_interactive();
        let mut styles = SymfonyStyle::with_error_style(input, output)?;
        styles
            .error_io()
            .comment(&["Quit this command with CONTROL-C."])?;
        if !very_verbose {
            styles.error_io().comment(&[
                "Re-run the command with a -vv option to see logs about consumed messages.",
            ])?;
        }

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

        styles.io().writeln_all(
            &[format!(
                "To retry all the messages, run <comment>messenger:consume {}</comment>",
                OutputFormatter::escape(failure_transport_name.as_deref().unwrap_or_default())
            )],
            0,
        )?;

        if ids.is_empty() {
            if !interactive {
                return Err(ConsoleError::Runtime(
                    "Message id must be passed when in non-interactive mode.".to_owned(),
                ));
            }

            self.run_interactive(failure_transport_name.as_deref(), &mut styles, should_force)?;

            return Ok(0);
        }

        self.retry_specific_ids(
            failure_transport_name.as_deref(),
            &ids,
            &mut styles,
            should_force,
        )?;

        if !self.should_stop() {
            styles.io().success(&["All done!"])?;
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
