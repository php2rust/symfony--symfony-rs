//! Port of Symfony\Component\Messenger\Command\ConsumeMessagesCommand.php:
//! `messenger:consume`.
//!
//! The bus is a [`RoutableMessageBusInterface`] (a `RoutableMessageBus`,
//! or a test's mock of it). Signals and the alarm of
//! `--keepalive` go through the console's pcntl emulation, whose pending
//! signals `DispatchPcntlSignalListener` handles between two messages.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Command/ConsumeMessagesCommand.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::numeric::{is_numeric, string_to_float};
use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use psr_log::{LoggerInterface, context};
use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::command::signalable_command_interface::SignalableCommandInterface;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::helper::command_invocation::{Invoked, format_escaped};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::IS_ARRAY;
use symfony_console::input::input_option::{
    Shortcut, VALUE_IS_ARRAY, VALUE_NONE, VALUE_OPTIONAL, VALUE_REQUIRED,
};
use symfony_console::output::output::{OutputInterface, VERBOSITY_VERBOSE};
use symfony_console::question::question::Question;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_event_dispatcher::{EventDispatcherInterface, EventSubscriber, ScopedEventDispatcher};
use symfony_event_dispatcher_contracts::EventDispatcherInterface as ContractsEventDispatcher;
use symfony_rate_limiter::RateLimiterFactoryInterface;

use super::abstract_failed_messages_command::string;
use super::failed_messages_retry_command::{SIGALRM, SIGINT, SIGQUIT, SIGTERM};
use super::{Result, console_error};
use crate::container::ContainerInterface;
use crate::cooldown::CooldownStrategyInterface;
use crate::event_listener::{
    ResetServicesListener, StopWorkerOnFailureLimitListener, StopWorkerOnMemoryLimitListener,
    StopWorkerOnMessageLimitListener,
};
use crate::execution::{
    MessageExecutionStrategyInterface, ParallelExecutionStrategy, WorkerFactory,
};
use crate::message_bus::MessageBusInterface;
use crate::routable_message_bus::RoutableMessageBusInterface;
use crate::transport::receiver::{Receiver, ReceiverInterface};
use crate::worker::{RunOptions, Worker, WorkerOptions};

const DEFAULT_KEEPALIVE_INTERVAL: i64 = 5;

/// The subscribers the options ask for, and what they stop the worker
/// on.
type Subscribers = (Vec<Arc<dyn EventSubscriber>>, Vec<String>);

/// The state that `handleSignal()` shares with a running command.
#[derive(Default)]
struct State {
    should_stop: AtomicBool,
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
                logger.debug(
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

        Ok(None)
    }
}

/// The constructor's optional arguments.
#[derive(Default)]
pub struct ConsumeOptions {
    pub logger: Option<Arc<dyn LoggerInterface>>,
    pub receiver_names: Vec<String>,
    pub reset_services_listener: Option<Arc<ResetServicesListener>>,
    pub bus_ids: Vec<String>,
    pub rate_limiter_locator: Option<Arc<dyn ContainerInterface<dyn RateLimiterFactoryInterface>>>,
    pub signals: Option<Vec<i64>>,
    /// In place of `$console`, the entry point of the workers that
    /// `--concurrency` starts: boots the application of one worker.
    pub worker_factory: Option<WorkerFactory>,
    pub cooldown_strategy_locator:
        Option<Arc<dyn ContainerInterface<dyn CooldownStrategyInterface>>>,
}

/// `ConsumeMessagesCommand`.
pub struct ConsumeMessagesCommand {
    routable_bus: Arc<dyn RoutableMessageBusInterface>,
    receiver_locator: Arc<dyn ContainerInterface<dyn ReceiverInterface>>,
    event_dispatcher: Arc<dyn EventDispatcherInterface>,
    options: ConsumeOptions,
    state: Arc<State>,
}

/// `InvalidOptionException`.
fn invalid_option(message: String) -> ConsoleError {
    ConsoleError::InvalidOption(message)
}

/// The `BadMethodCallException` of an immutable dispatcher.
fn dispatcher_error(error: impl std::fmt::Display) -> ConsoleError {
    ConsoleError::Other {
        class: "BadMethodCallException".to_owned(),
        message: error.to_string(),
    }
}

/// The values of an array option or argument.
fn list(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(values) => values.iter().map(|(_, value)| value.clone()).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn lossy(value: &Value) -> String {
    string(value).to_string_lossy().into_owned()
}

/// `is_numeric($value)`.
fn numeric(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Float(_) => true,
        Value::String(s) => is_numeric(s.as_bytes()),
        _ => false,
    }
}

/// `intval($digits, $radix)` of the digits after a prefix: the leading
/// digits of that radix.
fn leading_int(digits: &str, radix: u32) -> f64 {
    let end = digits
        .char_indices()
        .find(|(_, c)| !c.is_digit(radix))
        .map_or(digits.len(), |(i, _)| i);
    i64::from_str_radix(&digits[..end], radix).map_or(0.0, |n| {
        #[expect(clippy::cast_precision_loss, reason = "PHP's int to float")]
        let n = n as f64;
        n
    })
}

/// `convertToBytes($memoryLimit)`.
fn convert_to_bytes(memory_limit: &str) -> i64 {
    let memory_limit = memory_limit.to_lowercase();
    let max = memory_limit.trim_start_matches('+');
    let mut max = if let Some(hex) = max.strip_prefix("0x") {
        leading_int(hex, 16)
    } else if max.starts_with('0') && max[1..].starts_with(|c: char| c.is_ascii_digit()) {
        leading_int(max, 8)
    } else {
        string_to_float(max.as_bytes())
    };

    let unit = memory_limit.trim_end_matches('b').chars().last();
    let shifts = match unit {
        Some('t') => 4,
        Some('g') => 3,
        Some('m') => 2,
        Some('k') => 1,
        _ => 0,
    };
    for _ in 0..shifts {
        max *= 1024.0;
    }

    ops::float_to_int(max)
}

/// `0 === $previousExitCode ? 128 + $signal : $previousExitCode`.
#[expect(
    clippy::single_option_map,
    reason = "shared by the two commands that handle signals"
)]
pub(super) fn forced_exit_code(signal: i64, previous_exit_code: Option<i64>) -> Option<i64> {
    previous_exit_code.map(|code| if 0 == code { 128 + signal } else { code })
}

impl ConsumeMessagesCommand {
    /// `new ConsumeMessagesCommand($routableBus, $receiverLocator,
    /// $eventDispatcher, ...)`.
    ///
    /// # Errors
    ///
    /// What configuring the command throws.
    pub fn command(
        routable_bus: Arc<dyn RoutableMessageBusInterface>,
        receiver_locator: Arc<dyn ContainerInterface<dyn ReceiverInterface>>,
        event_dispatcher: Arc<dyn EventDispatcherInterface>,
        mut options: ConsumeOptions,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                routable_bus,
                receiver_locator,
                event_dispatcher,
                state: Arc::new(State {
                    logger: options.logger.clone(),
                    signals: options.signals.take(),
                    ..State::default()
                }),
                options,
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

    /// The receiver names the arguments give: the configured names
    /// matching each pattern (`preg_grep('{^...$}')`); an argument that
    /// matches none stands for itself.
    fn receiver_names_of(&self, receivers: &[Value]) -> Result<Vec<String>> {
        let mut receiver_names = Vec::new();
        for receiver in receivers {
            let mut pattern = b"{^".to_vec();
            pattern.extend_from_slice(string(receiver).as_bytes());
            pattern.extend_from_slice(b"$}");
            let Ok(pcre) = Pcre::new(&pattern) else {
                // preg_grep() gives false, which array_merge() refuses
                return Err(ConsoleError::Thrown(
                    php2rs_compatibility_tools::value::Thrown::new(
                        "TypeError",
                        "array_merge(): Argument #2 must be of type array, false given",
                        0,
                    ),
                ));
            };
            let before = receiver_names.len();
            for name in &self.options.receiver_names {
                if pcre.is_match(name.as_bytes()).unwrap_or(false) {
                    receiver_names.push(name.clone());
                }
            }
            if receiver_names.len() == before {
                receiver_names.push(lossy(receiver));
            }
        }
        let mut unique: Vec<String> = Vec::new();
        for name in receiver_names {
            if !unique.contains(&name) {
                unique.push(name);
            }
        }
        Ok(unique)
    }

    /// The subscribers the options ask for, with what they stop on.
    fn subscribers(&self, input: &Input, reset_interval: Option<i64>) -> Result<Subscribers> {
        let mut subscribers: Vec<Arc<dyn EventSubscriber>> = Vec::new();
        if let Some(listener) = &self.options.reset_services_listener {
            listener.set_interval(match reset_interval {
                Some(interval) if interval > 0 => interval,
                _ => 1,
            });
            if reset_interval.is_some_and(|interval| interval > 0) {
                subscribers.push(Arc::clone(listener) as Arc<dyn EventSubscriber>);
            }
        }

        let mut stops_when = Vec::new();
        let limit = input.get_option("limit")?;
        if !matches!(limit, Value::Null) {
            if !numeric(&limit) || !ops::less(&Value::Int(0), &limit) {
                return Err(invalid_option(format!(
                    "Option \"limit\" must be a positive integer, \"{}\" passed.",
                    lossy(&limit)
                )));
            }

            stops_when.push(format!("processed {} messages", lossy(&limit)));
            subscribers.push(Arc::new(
                StopWorkerOnMessageLimitListener::new(
                    ops::to_int(&limit),
                    self.options.logger.clone(),
                )
                .map_err(console_error)?,
            ));
        }

        let failure_limit = input.get_option("failure-limit")?;
        if failure_limit.is_truthy() {
            stops_when.push(format!("reached {} failed messages", lossy(&failure_limit)));
            subscribers.push(Arc::new(
                StopWorkerOnFailureLimitListener::new(
                    ops::to_int(&failure_limit),
                    self.options.logger.clone(),
                )
                .map_err(console_error)?,
            ));
        }

        let memory_limit = input.get_option("memory-limit")?;
        if memory_limit.is_truthy() {
            let memory_limit = lossy(&memory_limit);
            stops_when.push(format!("exceeded {memory_limit} of memory"));
            subscribers.push(Arc::new(StopWorkerOnMemoryLimitListener::new(
                convert_to_bytes(&memory_limit),
                self.options.logger.clone(),
                None,
            )));
        }

        let time_limit = input.get_option("time-limit")?;
        if !matches!(time_limit, Value::Null) {
            if !numeric(&time_limit) || !ops::less(&Value::Int(0), &time_limit) {
                return Err(invalid_option(format!(
                    "Option \"time-limit\" must be a positive integer, \"{}\" passed.",
                    lossy(&time_limit)
                )));
            }

            stops_when.push(format!("been running for {}s", lossy(&time_limit)));
        }

        if input.get_option("stop-when-empty")?.is_truthy() {
            stops_when.push("found no message left in the transports".to_owned());
        }

        stops_when.push(format!(
            "received a stop signal via the {} command",
            format_escaped(Invoked::Name("messenger:stop-workers"), None)
        ));
        Ok((subscribers, stops_when))
    }

    /// The receiver names `--all`, `--exclude-receivers` and the
    /// `receivers` argument select.
    fn selected_receiver_names(
        &self,
        input: &Input,
        all: bool,
        exclude_receivers: &Value,
    ) -> Result<Vec<String>> {
        let mut receiver_names = if all {
            self.options.receiver_names.clone()
        } else {
            self.receiver_names_of(&list(&input.get_argument("receivers")?))?
        };

        if receiver_names.is_empty() {
            return Err(ConsoleError::Runtime(
                "Please pass at least one receiver.".to_owned(),
            ));
        }

        if all && exclude_receivers.is_truthy() {
            let excluded: Vec<String> = list(exclude_receivers).iter().map(lossy).collect();
            receiver_names.retain(|name| !excluded.contains(name));

            if receiver_names.is_empty() {
                return Err(ConsoleError::Runtime(
                    "All transports/receivers have been excluded, please specify at least one to consume from."
                        .to_owned(),
                ));
            }
        }

        Ok(receiver_names)
    }

    /// The messages before the worker runs.
    fn print_start(
        input: &Input,
        output: &mut dyn OutputInterface,
        receivers_count: usize,
        receiver_names: &[String],
        mut stops_when: Vec<String>,
        verbosity: i64,
    ) -> Result<()> {
        let mut styles = SymfonyStyle::with_error_style(input, output)?;
        styles.io().success(&[&format!(
            "Consuming messages from transport{} \"{}\".",
            if receivers_count > 1 { "s" } else { "" },
            receiver_names.join(", ")
        )])?;

        if let Some(last) = stops_when.pop() {
            let stops_when = if stops_when.is_empty() {
                last
            } else {
                format!("{} or {last}", stops_when.join(", "))
            };
            styles.error_io().comment(&[&format!(
                "The worker will automatically exit once it has {stops_when}."
            )])?;
        }

        styles
            .error_io()
            .comment(&["Quit the worker with CONTROL-C."])?;

        if VERBOSITY_VERBOSE > verbosity {
            styles.error_io().comment(&[
                "Re-run the command with a -vv option to see logs about consumed messages.",
            ])?;
        }
        Ok(())
    }

    /// The worker's `run()` options.
    fn run_options(input: &Input, concurrency: i64) -> Result<RunOptions> {
        let time_limit = input.get_option("time-limit")?;
        let queues = input.get_option("queues")?;
        let bus_name = input.get_option("bus")?;
        let fetch_size = input.get_option("fetch-size")?;
        let mut options = RunOptions {
            sleep: ops::float_to_int(ops::to_float(&input.get_option("sleep")?) * 1_000_000.0),
            time_limit: (!matches!(time_limit, Value::Null)).then(|| {
                #[expect(clippy::cast_precision_loss, reason = "(int) $timeLimit as seconds")]
                let seconds = ops::to_int(&time_limit) as f64;
                seconds
            }),
            stop_when_empty: input.get_option("stop-when-empty")?.is_truthy(),
            ..RunOptions::default()
        };
        if queues.is_truthy() {
            options.queues = Some(list(&queues).iter().map(lossy).collect());
        }

        options.fetch_size = Some(if matches!(fetch_size, Value::Null) {
            concurrency
        } else {
            ops::to_int(&fetch_size)
        });
        if bus_name.is_truthy() {
            options.bus_name = Some(lossy(&bus_name));
        }
        Ok(options)
    }

    /// The receivers to consume, their rate limiters and their cooldown
    /// strategies.
    #[expect(clippy::type_complexity, reason = "three lists by name")]
    fn receivers(
        &self,
        receiver_names: &mut Vec<String>,
    ) -> Result<(
        Vec<(String, Receiver)>,
        Vec<(String, Arc<dyn RateLimiterFactoryInterface>)>,
        Vec<(String, Arc<dyn CooldownStrategyInterface>)>,
    )> {
        let mut receivers = Vec::new();
        let mut rate_limiters = Vec::new();
        let mut cooldown_strategies = Vec::new();
        for receiver_name in receiver_names.clone() {
            if !self.receiver_locator.has(&receiver_name) {
                let mut message = format!("The receiver \"{receiver_name}\" does not exist.");
                if !self.options.receiver_names.is_empty() {
                    message = format!(
                        "{message} Valid receivers are: {}.",
                        self.options.receiver_names.join(", ")
                    );
                }

                return Err(ConsoleError::Runtime(message));
            }

            let receiver = self
                .receiver_locator
                .get(&receiver_name)
                .ok_or_else(|| super::not_found(&receiver_name))?;
            if receiver.is_sync_transport() {
                if let Some(idx) = receiver_names.iter().position(|n| *n == receiver_name) {
                    receiver_names.remove(idx);
                }

                continue;
            }

            receivers.push((receiver_name.clone(), receiver));
            if let Some(locator) = &self.options.rate_limiter_locator
                && locator.has(&receiver_name)
                && let Some(limiter) = locator.get(&receiver_name)
            {
                rate_limiters.push((receiver_name.clone(), limiter));
            }

            if let Some(strategy) = self
                .options
                .cooldown_strategy_locator
                .as_ref()
                .and_then(|locator| locator.get(&receiver_name))
            {
                cooldown_strategies.push((receiver_name, strategy));
            }
        }
        Ok((receivers, rate_limiters, cooldown_strategies))
    }

    /// The strategy of `--concurrency`.
    fn parallel_strategy(
        &self,
        input: &Input,
        concurrency: i64,
        reset_interval: i64,
    ) -> Result<Option<Arc<dyn MessageExecutionStrategyInterface>>> {
        if concurrency <= 1 {
            return Ok(None);
        }

        let Some(factory) = &self.options.worker_factory else {
            return Err(ConsoleError::Runtime(
                "Parallel message execution requires the console entry point to be configured."
                    .to_owned(),
            ));
        };

        let memory_limit = input.get_option("memory-limit")?;
        Ok(Some(Arc::new(ParallelExecutionStrategy::new(
            Arc::clone(factory),
            usize::try_from(concurrency).unwrap_or(usize::MAX),
            reset_interval,
            memory_limit
                .is_truthy()
                .then(|| convert_to_bytes(&lossy(&memory_limit))),
            self.options.logger.clone(),
        ))))
    }
}

impl CommandHandler for ConsumeMessagesCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Messenger\\Command\\ConsumeMessagesCommand"
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        Some(Arc::clone(&self.state) as Arc<dyn SignalableCommandInterface>)
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "messenger:consume",
            Some("Consume messages"),
            &[],
            false,
            None,
            &[],
        ))
    }

    #[expect(clippy::too_many_lines, reason = "upstream's definition and help")]
    fn configure(&mut self, command: &mut Command) -> Result<()> {
        let default_receiver_name = match self.options.receiver_names.as_slice() {
            [name] => Value::Array(PhpArray::list([Value::from(name.as_str())])),
            _ => Value::Array(PhpArray::new()),
        };

        command
            .add_argument(
                "receivers",
                Some(IS_ARRAY),
                "Names or regular expression patterns of the receivers/transports to consume in order of priority",
                default_receiver_name,
                SuggestedValues::None,
            )?
            .add_option(
                "limit",
                Shortcut::One("l"),
                Some(VALUE_REQUIRED),
                "Limit the number of received messages",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "failure-limit",
                Shortcut::One("f"),
                Some(VALUE_REQUIRED),
                "The number of failed messages the worker can consume",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "memory-limit",
                Shortcut::One("m"),
                Some(VALUE_REQUIRED),
                "The memory limit the worker can consume",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "time-limit",
                Shortcut::One("t"),
                Some(VALUE_REQUIRED),
                "The time limit in seconds the worker can handle new messages",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "stop-when-empty",
                Shortcut::None,
                Some(VALUE_NONE),
                "Stop the worker once the transports have no message left instead of waiting for new ones",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "sleep",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "Seconds to sleep before asking for new messages after no messages were found",
                Value::Int(1),
                SuggestedValues::None,
            )?
            .add_option(
                "bus",
                Shortcut::One("b"),
                Some(VALUE_REQUIRED),
                "Name of the bus to which received messages should be dispatched (if not passed, bus is determined automatically)",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "queues",
                Shortcut::None,
                Some(VALUE_REQUIRED | VALUE_IS_ARRAY),
                "Limit receivers to only consume from the specified queues",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "no-reset",
                Shortcut::None,
                Some(VALUE_OPTIONAL),
                "Do not reset container services after each message, or pass a number to reset every N messages",
                Value::Bool(false),
                SuggestedValues::None,
            )?
            .add_option(
                "all",
                Shortcut::None,
                Some(VALUE_NONE),
                "Consume messages from all receivers",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "exclude-receivers",
                Shortcut::None,
                Some(VALUE_REQUIRED | VALUE_IS_ARRAY),
                "Exclude specific receivers/transports from consumption (can only be used with --all)",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "keepalive",
                Shortcut::None,
                Some(VALUE_OPTIONAL),
                "Whether to use the transport's keepalive mechanism if implemented",
                Value::Int(DEFAULT_KEEPALIVE_INTERVAL),
                SuggestedValues::None,
            )?
            .add_option(
                "concurrency",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "The number of concurrent messages to process",
                Value::Int(1),
                SuggestedValues::None,
            )?
            .add_option(
                "fetch-size",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "The number of messages to fetch per call to the transport (defaults to --concurrency)",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(include_str!("consume_messages_command_help.txt"));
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
                value => ops::to_int(&value),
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

        if input.get_option("exclude-receivers")?.is_truthy()
            && !input.get_option("all")?.is_truthy()
        {
            return Err(invalid_option(
                "The \"--exclude-receivers\" option can only be used with the \"--all\" option."
                    .to_owned(),
            ));
        }

        let concurrency = input.get_option("concurrency")?;
        if !numeric(&concurrency) || 0 >= ops::to_int(&concurrency) {
            return Err(invalid_option(format!(
                "Option \"concurrency\" must be a positive integer, \"{}\" passed.",
                lossy(&concurrency)
            )));
        }

        let fetch_size = input.get_option("fetch-size")?;
        if !matches!(fetch_size, Value::Null) {
            let mut min_range = PhpArray::new();
            min_range.insert("min_range", Value::Int(1));
            let mut options = PhpArray::new();
            options.insert("options", Value::Array(min_range));
            if !matches!(
                filter_var(&fetch_size, FILTER_VALIDATE_INT, &Value::Array(options)),
                Ok(Value::Int(_))
            ) {
                return Err(invalid_option(format!(
                    "Option \"fetch-size\" must be a positive integer, \"{}\" passed.",
                    lossy(&fetch_size)
                )));
            }
        }
        Ok(())
    }

    fn interact(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        if input.get_option("all")?.is_truthy() {
            return Ok(());
        }

        let receiver_names = &self.options.receiver_names;
        if !receiver_names.is_empty() && !input.get_argument("receivers")?.is_truthy() {
            let names = Value::Array(PhpArray::list(
                receiver_names.iter().map(|name| Value::from(name.as_str())),
            ));
            if receiver_names.len() == 1 {
                input.set_argument("receivers", names)?;

                return Ok(());
            }

            let answer = {
                let mut io = SymfonyStyle::new(input, output)?;

                io.block(
                    &["Which transports/receivers do you want to consume?"],
                    None,
                    Some("fg=white;bg=blue"),
                    " ",
                    true,
                    true,
                )?;

                io.writeln_all(
                    &["Choose which receivers you want to consume messages from in order of priority."],
                    0,
                )?;
                if receiver_names.len() > 1 {
                    io.writeln_all(
                        &[format!(
                            "Hint: to consume from multiple, use a list of their names, e.g. <comment>{}</comment>",
                            receiver_names.join(", ")
                        )],
                        0,
                    )?;
                }

                let Value::Array(choices) = names else {
                    return Ok(());
                };
                let mut question =
                    Question::choice("Select receivers to consume:", choices, Value::Int(0))?;
                question.set_multiselect(true);

                io.ask_question(&question)?
            };
            input.set_argument("receivers", answer)?;
        }
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let exclude_receivers = input.get_option("exclude-receivers")?;
        let all = input.get_option("all")?.is_truthy();
        if exclude_receivers.is_truthy() && !all {
            return Err(invalid_option(
                "The \"--exclude-receivers\" option can only be used with the \"--all\" option."
                    .to_owned(),
            ));
        }

        let mut receiver_names = self.selected_receiver_names(input, all, &exclude_receivers)?;

        let (receivers, rate_limiters, cooldown_strategies) =
            self.receivers(&mut receiver_names)?;

        let no_reset = input.get_option("no-reset")?;
        let reset_interval = match &no_reset {
            Value::Bool(false) => Some(1),
            Value::Null => Some(0),
            value => match filter_var(
                value,
                FILTER_VALIDATE_INT,
                &Value::Int(FILTER_NULL_ON_FAILURE),
            ) {
                Ok(Value::Int(interval)) => Some(interval),
                _ => None,
            },
        };

        if 0 > reset_interval.unwrap_or(-1) {
            return Err(invalid_option(format!(
                "Option \"no-reset\" must be a positive integer, \"{}\" passed.",
                lossy(&no_reset)
            )));
        }

        let (subscribers, stops_when) = self.subscribers(input, reset_interval)?;
        let bus_name = input.get_option("bus")?;
        let verbosity = output.get_verbosity();

        Self::print_start(
            input,
            output,
            receivers.len(),
            &receiver_names,
            stops_when,
            verbosity,
        )?;

        let bus: Arc<dyn MessageBusInterface> = if bus_name.is_truthy() {
            self.routable_bus
                .get_message_bus(&lossy(&bus_name))
                .map_err(console_error)?
        } else {
            Arc::clone(&self.routable_bus) as Arc<dyn MessageBusInterface>
        };

        let concurrency = ops::to_int(&input.get_option("concurrency")?);
        let strategy = self.parallel_strategy(input, concurrency, reset_interval.unwrap_or(0))?;

        let contracts_dispatcher: Arc<dyn ContractsEventDispatcher> = if subscribers.is_empty() {
            self.event_dispatcher.clone()
        } else {
            let scoped = ScopedEventDispatcher::new(Arc::clone(&self.event_dispatcher));
            for subscriber in subscribers {
                scoped
                    .add_subscriber(subscriber)
                    .map_err(dispatcher_error)?;
            }
            Arc::new(scoped)
        };
        let worker = Worker::new(
            receivers,
            bus,
            WorkerOptions {
                event_dispatcher: Some(contracts_dispatcher),
                logger: self.options.logger.clone(),
                rate_limiters: Some(rate_limiters),
                message_execution_strategy: strategy.clone(),
                cooldown_strategies,
                ..WorkerOptions::default()
            },
        );
        *self
            .state
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(worker.clone());
        if self.state.should_stop.load(Ordering::SeqCst) {
            worker.stop();
        }
        let options = Self::run_options(input, concurrency)?;

        let result = worker.run(&options);
        *self
            .state
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        self.state.should_stop.store(false, Ordering::SeqCst);

        if let Some(strategy) = strategy {
            strategy.shutdown();
        }
        result.map_err(console_error)?;

        Ok(0)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("receivers") {
            let completion_value = input.get_completion_value();
            let given: Vec<String> = list(&input.input().get_argument("receivers")?)
                .iter()
                .map(lossy)
                .filter(|name| name != completion_value)
                .collect();
            let names: Vec<Value> = self
                .options
                .receiver_names
                .iter()
                .filter(|name| !given.contains(name))
                .map(|name| Value::from(name.as_str()))
                .collect();
            suggestions.suggest_values(&names);

            return Ok(());
        }

        if input.must_suggest_option_values_for("bus") {
            let ids: Vec<Value> = self
                .options
                .bus_ids
                .iter()
                .map(|id| Value::from(id.as_str()))
                .collect();
            suggestions.suggest_values(&ids);
        }

        if input.must_suggest_option_values_for("exclude-receivers") {
            let names: Vec<Value> = self
                .options
                .receiver_names
                .iter()
                .map(|name| Value::from(name.as_str()))
                .collect();
            suggestions.suggest_values(&names);
        }
        Ok(())
    }
}
