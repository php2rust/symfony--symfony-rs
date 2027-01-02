//! Port of Symfony\Component\Messenger\Command\FailedMessagesRetryCommand.php:
//! `messenger:failed:retry`.
//!
//! PHP's `WorkerMessageReceivedEvent` listener writes to the command's
//! output and asks what to do while the worker runs. Here the worker
//! runs on a scoped thread and its listener sends each received envelope
//! to the command's thread, which shows it, asks, and sends the choice
//! back; the worker waits for the answer, as PHP's single thread does.
//!
//! Signals and the alarm of `--keepalive` go through the console's pcntl
//! emulation: the command's thread handles the pending ones while it
//! waits for the worker.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/FailedMessagesRetryCommand.php

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use psr_log::{LoggerInterface, context};
use symfony_clock::PsrClockInterface;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::command::signalable_command_interface::SignalableCommandInterface;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::IS_ARRAY;
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::{StyleWithErrorStyle, SymfonyStyle};
use symfony_console::{ConsoleError, pcntl};
use symfony_event_dispatcher::{
    EventDispatcherInterface, Listener, ListenerIntrospectionInterface as _, ScopedEventDispatcher,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface as ContractsEventDispatcher;

use super::abstract_failed_messages_command::{
    DEFAULT_TRANSPORT_OPTION, FailedMessagesBase, FailureTransports, add_filter_options, runtime,
    string,
};
use super::consume_messages_command::forced_exit_code;
use super::{Result, console_error};
use crate::Envelope;
use crate::event::{WorkerMessageReceivedEvent, WorkerMessageSkipEvent};
use crate::event_listener::StopWorkerOnMessageLimitListener;
use crate::exception::{ThrowableError, thrown};
use crate::failure::FailedMessageRepository;
use crate::message_bus::MessageBusInterface;
use crate::stamp::{ReceivedStamp, SentToFailureTransportStamp, TrustStamp};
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
    /// What to print as an error.
    Error(String),
    /// The worker stopped.
    Done(crate::exception::Result<()>),
}

/// `$this->scopedDispatcher`.
type Dispatcher = ScopedEventDispatcher<Arc<dyn EventDispatcherInterface>>;

/// How to retry the messages.
#[expect(clippy::struct_excessive_bools, reason = "two options of the command")]
struct RunWith {
    dispatcher: Arc<Dispatcher>,
    should_force: bool,
    should_redispatch: bool,
}

/// The state that `handleSignal()` shares with a running command.
#[derive(Default)]
struct State {
    should_stop: AtomicBool,
    force_exit: AtomicBool,
    redispatch_failed: AtomicBool,
    skipped_ids: Mutex<HashSet<PhpString>>,
    worker: Mutex<Option<Worker>>,
    /// The application's alarm interval (`--keepalive`).
    alarm_interval: Mutex<Option<i64>>,
    logger: Option<Arc<dyn LoggerInterface>>,
    signals: Option<Vec<i64>>,
}

/// `getSubscribedSignals()` and `handleSignal()`: an application calls
/// them while the command runs, so they work on the shared state.
impl SignalableCommandInterface for State {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>> {
        Ok(self
            .signals
            .clone()
            .unwrap_or_else(|| vec![SIGTERM, SIGINT, SIGQUIT, SIGALRM]))
    }

    fn handle_signal(&self, signal: i64, previous_exit_code: Option<i64>) -> Result<Option<i64>> {
        let worker = self
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(worker) = worker else {
            if signal != SIGALRM {
                self.should_stop.store(true, Ordering::SeqCst);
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
                .alarm_interval
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            worker.keepalive(interval).map_err(console_error)?;

            return Ok(None);
        }

        if signal == SIGINT && self.should_stop.load(Ordering::SeqCst) {
            if let Some(logger) = &self.logger {
                logger.info(
                    "Received signal {signal} again, forcing exit.",
                    context([
                        ("signal", Value::Int(signal)),
                        ("transport_names", transport_names()),
                    ]),
                );
            }

            return Ok(forced_exit_code(signal, previous_exit_code));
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
        self.should_stop.store(true, Ordering::SeqCst);

        Ok(self.force_exit.load(Ordering::SeqCst).then_some(0))
    }
}

/// `FailedMessagesRetryCommand`.
pub struct FailedMessagesRetryCommand {
    base: FailedMessagesBase,
    message_bus: Arc<dyn MessageBusInterface>,
    event_dispatcher: Arc<dyn EventDispatcherInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
    state: Arc<State>,
}

/// The constructor's optional arguments.
#[derive(Default)]
pub struct RetryOptions {
    pub logger: Option<Arc<dyn LoggerInterface>>,
    pub php_serializer: Option<Arc<PhpSerializer>>,
    pub signals: Option<Vec<i64>>,
    pub clock: Option<Arc<dyn PsrClockInterface>>,
}

impl FailedMessagesRetryCommand {
    /// `new FailedMessagesRetryCommand($globalReceiverName,
    /// $failureTransports, $messageBus, $eventDispatcher, $logger,
    /// $phpSerializer, $signals, $clock)`.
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
                    options.clock,
                ),
                message_bus,
                event_dispatcher,
                state: Arc::new(State {
                    logger: options.logger.clone(),
                    signals: options.signals,
                    ..State::default()
                }),
                logger: options.logger,
            },
            None,
        )
    }

    /// `getSubscribedSignals()`.
    pub fn get_subscribed_signals(&self) -> Vec<i64> {
        self.state.get_subscribed_signals().unwrap_or_default()
    }

    /// `handleSignal($signal, $previousExitCode)`: the exit code, or
    /// `None` for `false`.
    ///
    /// # Errors
    ///
    /// What the worker's keepalive throws.
    pub fn handle_signal(
        &self,
        signal: i64,
        previous_exit_code: Option<i64>,
    ) -> Result<Option<i64>> {
        self.state.handle_signal(signal, previous_exit_code)
    }

    fn should_stop(&self) -> bool {
        self.state.should_stop.load(Ordering::SeqCst)
    }

    /// `$this->skippedIds`.
    fn skipped_ids(&self) -> MutexGuard<'_, HashSet<PhpString>> {
        self.state
            .skipped_ids
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn redispatch_failed(&self) -> bool {
        self.state.redispatch_failed.load(Ordering::SeqCst)
    }

    /// `runInteractive($failureTransportName, $io, $errorIo, $shouldForce, $shouldRedispatch)`.
    fn run_interactive(
        &self,
        failure_transport_name: Option<&str>,
        styles: &mut StyleWithErrorStyle<'_>,
        options: &RunWith,
    ) -> Result<()> {
        let name = failure_transport_name.unwrap_or_default();
        let receiver = self
            .base
            .repository
            .get_receiver(failure_transport_name)
            .map_err(console_error)?;
        let mut count = 0;
        self.skipped_ids().clear();
        if receiver.as_listable_receiver().is_some() {
            // for listable receivers, find the messages one-by-one
            // this avoids using get(), which for some less-robust
            // transports (like Doctrine), will cause the message
            // to be temporarily "acked", even if the user aborts
            // handling the message
            while !self.should_stop() {
                let limit = i64::try_from(self.skipped_ids().len() + 1).unwrap_or(i64::MAX);
                let envelope = self
                    .base
                    .repository
                    .all(failure_transport_name, None, Some(limit))
                    .map_err(console_error)?
                    .into_iter()
                    .find(|envelope| {
                        let id = string(&FailedMessageRepository::get_message_id(envelope));
                        !self.skipped_ids().contains(&id)
                    });

                // break the loop if all messages are consumed
                let Some(envelope) = envelope else {
                    break;
                };
                count += 1;

                self.retry_specific_envelopes(
                    vec![envelope],
                    failure_transport_name,
                    styles,
                    options,
                )?;
            }
        } else {
            // get() and ask messages one-by-one
            count = self.run_worker(name, receiver, styles, options)?;
        }

        // avoid success message if nothing was processed
        if 1 <= count && !self.should_stop() && !self.redispatch_failed() {
            styles
                .io()
                .success(&["All failed messages have been handled, removed or skipped!"])?;
        }
        Ok(())
    }

    /// `runWorker($failureTransportName, $receiver, $io, $errorIo,
    /// $shouldForce, $shouldRedispatch)`: the number of messages received.
    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn run_worker(
        &self,
        failure_transport_name: &str,
        receiver: Receiver,
        styles: &mut StyleWithErrorStyle<'_>,
        options: &RunWith,
    ) -> Result<usize> {
        let count = Arc::new(AtomicUsize::new(0));
        let (requests, asked) = mpsc::channel::<Request>();

        let listener = {
            let count = Arc::clone(&count);
            let requests = Mutex::new(requests.clone());
            let receiver = Arc::clone(&receiver);
            let state = Arc::clone(&self.state);
            let scoped_dispatcher = Arc::downgrade(&options.dispatcher);
            let message_bus = Arc::clone(&self.message_bus);
            let should_redispatch = options.should_redispatch;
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
                    if !should_redispatch {
                        return Ok(());
                    }
                    event.should_handle(Some(false));

                    let redispatched = message_bus.dispatch(
                        FailedMessageRepository::prepare_for_redispatch(&envelope).into_object(),
                        Vec::new(),
                    );
                    if let Err(e) = redispatched {
                        // the message is left on the failure transport so that
                        // it can be redispatched once the cause is fixed
                        state.redispatch_failed.store(true, Ordering::SeqCst);
                        let _ = requests
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .send(Request::Error(format!(
                                "The message could not be redispatched and was kept in the failure transport: {}",
                                e.message().to_string_lossy()
                            )));

                        return Ok(());
                    }

                    // ack the original envelope: the failure transport needs the
                    // stamps that were stripped from the redispatched one
                    return receiver
                        .ack(&envelope)
                        .map_err(|e| Box::new(ThrowableError(e)) as _);
                }

                if choice == Choice::Skip {
                    if scoped_dispatcher.upgrade().is_none_or(|dispatcher| {
                        !dispatcher.has_listeners(Some(WorkerMessageSkipEvent::CLASS))
                    }) {
                        return Err(Box::new(ThrowableError(thrown(
                            "Symfony\\Component\\Console\\Exception\\RuntimeException",
                            "Cannot requeue the skipped message because no skip listener is registered.",
                        ))));
                    }

                    let receiver_name = envelope
                        .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
                        .map_or_else(
                            || failure_transport_name.clone(),
                            |stamp| stamp.get_original_receiver_name().to_owned(),
                        );
                    // the worker adds the ReceivedStamp after this listener: without a TrustStamp, the message would look dispatched in this process
                    let skipped = if envelope.last(TrustStamp::CLASS).is_some() {
                        &envelope
                    } else {
                        &envelope.with_stamp(TrustStamp::untrusted())
                    };
                    let received_stamp = ReceivedStamp::new(failure_transport_name.clone());
                    let mut skip_event = WorkerMessageSkipEvent::new(
                        skipped.with_stamp(received_stamp),
                        receiver_name,
                    );
                    dispatcher.dispatch(&mut skip_event, None)?;
                    let id = FailedMessageRepository::get_message_id(skip_event.get_envelope());
                    state
                        .skipped_ids
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(string(&id));
                }

                event.should_handle(Some(false));
                receiver
                    .reject(&envelope)
                    .map_err(|e| Box::new(ThrowableError(e)) as _)
            })
        };
        options
            .dispatcher
            .add_listener(WorkerMessageReceivedEvent::CLASS, listener.clone(), 0)
            .map_err(dispatcher_error)?;

        let contracts_dispatcher: Arc<dyn ContractsEventDispatcher> =
            Arc::clone(&options.dispatcher) as _;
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
            self.answer(&asked, styles, options.should_force)
        });

        *self
            .state
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        options
            .dispatcher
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
        loop {
            let request = match asked.recv_timeout(Duration::from_millis(50)) {
                Ok(request) => request,
                Err(RecvTimeoutError::Timeout) => {
                    pcntl::tick()?;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            };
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
                Request::Error(message) => styles.error_io().error(&[&message])?,
                Request::Done(result) => return result.map_err(console_error),
            }
        }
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
    /// $shouldForce, $shouldRedispatch)`.
    fn retry_specific_ids(
        &self,
        failure_transport_name: Option<&str>,
        ids: &[Value],
        styles: &mut StyleWithErrorStyle<'_>,
        options: &RunWith,
    ) -> Result<()> {
        let receiver = self
            .base
            .repository
            .get_receiver(failure_transport_name)
            .map_err(console_error)?;

        if receiver.as_listable_receiver().is_none() {
            return Err(runtime(format!(
                "The \"{}\" receiver does not support retrying messages by id.",
                failure_transport_name.unwrap_or_default()
            )));
        }

        for id in ids {
            let envelope = self
                .base
                .repository
                .find(id, failure_transport_name)
                .map_err(console_error)?;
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
                options,
            )?;

            if self.should_stop() {
                break;
            }
        }
        Ok(())
    }

    /// `retrySpecificEnvelopes($envelopes, $failureTransportName, $io,
    /// $errorIo, $shouldForce, $shouldRedispatch)`.
    fn retry_specific_envelopes(
        &self,
        envelopes: Vec<Envelope>,
        failure_transport_name: Option<&str>,
        styles: &mut StyleWithErrorStyle<'_>,
        options: &RunWith,
    ) -> Result<()> {
        let receiver = self
            .base
            .repository
            .get_receiver(failure_transport_name)
            .map_err(console_error)?;

        for envelope in envelopes {
            let single_receiver: Receiver =
                Arc::new(SingleMessageReceiver::new(Arc::clone(&receiver), envelope));
            self.run_worker(
                failure_transport_name.unwrap_or_default(),
                single_receiver,
                styles,
                options,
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

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::clone(&self.state) as Arc<dyn SignalableCommandInterface>)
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
                "redispatch",
                Shortcut::None,
                Some(VALUE_NONE),
                "Redispatch messages to their configured transport instead of handling them synchronously",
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
            ;
        add_filter_options(command)?
            .set_help(concat!(
                "The <info>%command.name%</info> retries message in the failure transport.\n",
                "\n",
                "    <info>%command.invocation%</info>\n",
                "\n",
                "The command will interactively ask if each message should be retried,\n",
                "discarded or skipped.\n",
                "\n",
                "Some transports support retrying a specific message id, which comes\n",
                "from the <info>messenger:failed:show</info> command.\n",
                "\n",
                "    <info>%command.invocation% {id}</info>\n",
                "\n",
                "Or pass multiple ids at once to process multiple messages:\n",
                "\n",
                "<info>%command.invocation% {id1} {id2} {id3}</info>\n",
                "\n",
                "Add \"--redispatch\" to send selected messages through the bus again, allowing\n",
                "their configured transport to process them instead of this command:\n",
                "\n",
                "    <info>%command.invocation% {id1} {id2} --force --redispatch</info>\n",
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
                "Filters cannot be combined with message ids. Add \"--force\" to retry every matching message\n",
                "without being asked about each of them.\n",
                "",
            ));
        Ok(())
    }

    fn initialize(
        &mut self,
        command: &mut Command,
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
            if let Some(application) = command.get_application() {
                application.set_alarm_interval(Some(interval))?;
            }
        }
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "one upstream method")]
    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let mut ids: Vec<Value> = match input.get_argument("id")? {
            Value::Array(ids) => ids.iter().map(|(_, id)| id.clone()).collect(),
            Value::Null => Vec::new(),
            id => vec![id],
        };
        let filter = self.base.get_filter(input, !ids.is_empty())?;

        let dispatcher = ScopedEventDispatcher::new(Arc::clone(&self.event_dispatcher));
        dispatcher
            .add_subscriber(Arc::new(
                StopWorkerOnMessageLimitListener::new(1, None).map_err(console_error)?,
            ))
            .map_err(dispatcher_error)?;

        let very_verbose = output.is_very_verbose();
        let transport_option = input.get_option("transport")?;
        let options = RunWith {
            dispatcher: Arc::new(dispatcher),
            should_force: input.get_option("force")?.is_truthy(),
            should_redispatch: input.get_option("redispatch")?.is_truthy(),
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

        self.base
            .print_pending_messages_message(failure_transport_name.as_deref(), styles.io())?;

        styles.io().writeln_all(
            &[format!(
                "To retry all the messages, run <comment>{} {}</comment>",
                format_escaped(Invoked::Name("messenger:consume"), None),
                OutputFormatter::escape(failure_transport_name.as_deref().unwrap_or_default())
            )],
            0,
        )?;

        if !filter.is_empty() {
            if !self
                .base
                .repository
                .supports_listing(failure_transport_name.as_deref())
                .map_err(console_error)?
            {
                return Err(runtime(format!(
                    "The \"{}\" receiver does not support filtering messages.",
                    failure_transport_name.unwrap_or_default()
                )));
            }

            ids = self
                .base
                .matching_ids(failure_transport_name.as_deref(), &filter)?;

            if ids.is_empty() {
                return Err(runtime("No failed messages were found with this filter."));
            }
        }

        if ids.is_empty() {
            if !interactive {
                return Err(ConsoleError::Runtime(
                    "Message id must be passed when in non-interactive mode.".to_owned(),
                ));
            }

            self.run_interactive(failure_transport_name.as_deref(), &mut styles, &options)?;

            return Ok(0);
        }

        self.retry_specific_ids(
            failure_transport_name.as_deref(),
            &ids,
            &mut styles,
            &options,
        )?;

        if !self.should_stop() && !self.redispatch_failed() {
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
