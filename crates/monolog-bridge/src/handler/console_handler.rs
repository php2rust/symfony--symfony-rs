//! Port of Symfony\Bridge\Monolog\Handler\ConsoleHandler.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Handler/ConsoleHandler.php

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use monolog::handler::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use monolog::{Level, LogRecord, SharedFormatter, SharedProcessor};
use php2rs_compatibility_tools::value::Thrown;
use symfony_console::event::console_command_event::ConsoleCommandEvent;
use symfony_console::event::console_terminate_event::ConsoleTerminateEvent;
use symfony_console::input::input::Input;
use symfony_console::output::output::{
    VERBOSITY_DEBUG, VERBOSITY_NORMAL, VERBOSITY_QUIET, VERBOSITY_SILENT, VERBOSITY_VERBOSE,
    VERBOSITY_VERY_VERBOSE,
};
use symfony_console::output::shared_output::{SharedOutput, SharedOutputRef};
use symfony_console::{console_events, env};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, UndefinedMethod,
};

use crate::formatter::{ConsoleFormatter, ConsoleFormatterOptions};
use crate::processor::listener_type_error;

/// `Symfony\Bridge\Monolog\Handler\ConsoleHandler`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Handler\\ConsoleHandler";

const CHANNELS: &str = "SYMFONY_CONSOLE_LOG_CHANNELS";

/// The default `$verbosityLevelMap`.
pub const DEFAULT_VERBOSITY_LEVEL_MAP: [(i64, Level); 5] = [
    (VERBOSITY_QUIET, Level::Error),
    (VERBOSITY_NORMAL, Level::Warning),
    (VERBOSITY_VERBOSE, Level::Notice),
    (VERBOSITY_VERY_VERBOSE, Level::Info),
    (VERBOSITY_DEBUG, Level::Debug),
];

/// The constructor's arguments, with upstream's defaults.
#[derive(Clone, Default)]
pub struct ConsoleHandlerOptions {
    /// `$output`: none.
    pub output: Option<SharedOutputRef>,
    /// `$bubble` is `true` unless this is set: `Some(false)`.
    pub bubble: Option<bool>,
    /// `$verbosityLevelMap`: empty keeps the default map.
    pub verbosity_level_map: Vec<(i64, Level)>,
    /// `$consoleFormatterOptions`.
    pub console_formatter_options: ConsoleFormatterOptions,
    /// `$interactiveOnly`.
    pub interactive_only: bool,
}

/// The channels of the `SYMFONY_CONSOLE_LOG_CHANNELS` environment
/// variable: all when there are none.
#[derive(Debug, Default)]
struct Channels {
    names: Vec<String>,
    /// The names are the channels that are not written.
    exclude: bool,
}

/// `ConsoleHandler`: writes the records to the console output, at the
/// level the output's verbosity maps to.
///
/// Logs can also be restricted to a subset of channels with the
/// `SYMFONY_CONSOLE_LOG_CHANNELS` environment variable, which takes a
/// comma-separated list of channels and is read when a command runs. `!`
/// before every channel excludes them instead. Included and excluded
/// channels cannot be combined.
pub struct ConsoleHandler {
    base: AbstractHandler,
    output: Mutex<Option<SharedOutput>>,
    /// `$this->input?->isInteractive()`, read when the input is set.
    input_interactive: Mutex<Option<bool>>,
    nested_command_depth: AtomicU64,
    channels: Mutex<Channels>,
    verbosity_level_map: Vec<(i64, Level)>,
    console_formatter_options: ConsoleFormatterOptions,
    interactive_only: bool,
}

impl std::fmt::Debug for ConsoleHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConsoleHandler")
            .field("base", &self.base)
            .field("interactive_only", &self.interactive_only)
            .finish_non_exhaustive()
    }
}

impl Default for ConsoleHandler {
    fn default() -> Self {
        Self::new(ConsoleHandlerOptions::default())
    }
}

impl ConsoleHandler {
    /// `new ConsoleHandler($output, $bubble, $verbosityLevelMap,
    /// $consoleFormatterOptions, $interactiveOnly)`. The level is set
    /// from the output's verbosity.
    pub fn new(options: ConsoleHandlerOptions) -> Self {
        let verbosity_level_map = if options.verbosity_level_map.is_empty() {
            DEFAULT_VERBOSITY_LEVEL_MAP.to_vec()
        } else {
            options.verbosity_level_map
        };
        Self {
            base: AbstractHandler::with_level(Level::Debug, options.bubble.unwrap_or(true)),
            output: Mutex::new(options.output.map(SharedOutput::new)),
            input_interactive: Mutex::default(),
            nested_command_depth: AtomicU64::new(0),
            channels: Mutex::default(),
            verbosity_level_map,
            console_formatter_options: options.console_formatter_options,
            interactive_only: options.interactive_only,
        }
    }

    fn output(&self) -> MutexGuard<'_, Option<SharedOutput>> {
        self.output.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn input_interactive(&self) -> Option<bool> {
        *self
            .input_interactive
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `getBubble()`: no bubbling for an interactive input when the
    /// handler is interactive only.
    pub fn get_bubble(&self) -> bool {
        if self.interactive_only && self.input_interactive() == Some(true) {
            return false;
        }
        self.base.get_bubble()
    }

    /// `setInput($input)`: before a command runs.
    pub fn set_input(&self, input: &Input) {
        *self
            .input_interactive
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(input.is_interactive());
    }

    /// `setOutput($output)`: the console output to write logs to.
    pub fn set_output(&self, output: SharedOutputRef) {
        *self.output() = Some(SharedOutput::new(output));
    }

    /// `close()`: disables the output.
    pub fn close_handler(&self) {
        *self
            .input_interactive
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        self.nested_command_depth.store(0, Ordering::SeqCst);
        *self.output() = None;
    }

    /// `onCommand($event)`: before a command runs, the handler takes its
    /// input and, for the outermost command, the error output of its
    /// output (when the event shares the output).
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when `SYMFONY_CONSOLE_LOG_CHANNELS`
    /// has included and excluded channels.
    pub fn on_command(&self, event: &ConsoleCommandEvent) -> Result<(), Thrown> {
        self.set_input(event.input());

        if self.nested_command_depth.fetch_add(1, Ordering::SeqCst) + 1 != 1 {
            return Ok(());
        }

        if let Some(channels) = env::env(CHANNELS)
            .or_else(|| env::server(CHANNELS))
            .or_else(|| env::getenv(CHANNELS))
        {
            self.set_channels(&channels)?;
        }

        if let Some(output) = event.shared_output() {
            *self.output() = Some(SharedOutput::error_output_of(output));
        }
        Ok(())
    }

    fn channels(&self) -> MutexGuard<'_, Channels> {
        self.channels.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `setChannels(explode(',', $channels))`.
    fn set_channels(&self, channels: &str) -> Result<(), Thrown> {
        let mut selected = self.channels();
        *selected = Channels::default();

        for channel in channels.split(',') {
            let channel = channel.trim_matches([' ', '\n', '\r', '\t', '\x0b', '\0']);
            if channel.is_empty() {
                continue;
            }
            let (exclude, channel) = channel
                .strip_prefix('!')
                .map_or((false, channel), |channel| (true, channel));

            if !selected.names.is_empty() && exclude != selected.exclude {
                return Err(Thrown::new(
                    "InvalidArgumentException",
                    "Cannot combine included and excluded channels in \"SYMFONY_CONSOLE_LOG_CHANNELS\".",
                    0,
                ));
            }

            selected.exclude = exclude;
            selected.names.push(channel.to_owned());
        }

        Ok(())
    }

    /// `isHandlingChannel($channel)`.
    fn is_handling_channel(&self, channel: &str) -> bool {
        let channels = self.channels();
        channels.names.is_empty()
            || channels.exclude != channels.names.iter().any(|name| name == channel)
    }

    /// `onTerminate($event)`: after the outermost command ran, the output
    /// is disabled.
    pub fn on_terminate(&self, _event: &ConsoleTerminateEvent) {
        let depth = self.nested_command_depth.load(Ordering::SeqCst);
        if depth > 0 {
            self.nested_command_depth.store(depth - 1, Ordering::SeqCst);
            if depth == 1 {
                self.close_handler();
            }
        }
    }

    /// `getSubscribedEvents()`.
    pub fn get_subscribed_events() -> Vec<(&'static str, Subscription)> {
        vec![
            (
                console_events::COMMAND,
                Subscription::Prioritized("onCommand", 255),
            ),
            (
                console_events::TERMINATE,
                Subscription::Prioritized("onTerminate", -255),
            ),
        ]
    }

    /// `getDefaultFormatter()`: a `ConsoleFormatter`, its colors and
    /// multiline mode from the output unless the options set them.
    fn get_default_formatter(&self) -> SharedFormatter {
        let options = match self.output().as_ref() {
            None => self.console_formatter_options.clone(),
            Some(output) => {
                let (decorated, verbosity) =
                    output.with(|output| (output.is_decorated(), output.get_verbosity()));
                ConsoleFormatterOptions {
                    colors: Some(decorated),
                    multiline: Some(VERBOSITY_DEBUG <= verbosity),
                    ..ConsoleFormatterOptions::default()
                }
                .replace(&self.console_formatter_options)
            }
        };
        Arc::new(ConsoleFormatter::new(&options))
    }

    /// `updateLevel()`: the level from the output's verbosity; `false`
    /// without an output, or for a silent one the map leaves out.
    fn update_level(&self) -> bool {
        let Some(verbosity) = self
            .output()
            .as_ref()
            .map(|output| output.with(|output| output.get_verbosity()))
        else {
            return false;
        };

        if let Some((_, level)) = self
            .verbosity_level_map
            .iter()
            .find(|(v, _)| *v == verbosity)
        {
            self.base.set_level(*level).ok();
        } else if verbosity == VERBOSITY_SILENT {
            return false;
        } else {
            self.base.set_level(Level::Debug).ok();
        }

        true
    }

    /// `write($record)`: at this point we've determined for sure that we
    /// want to output the record, so use the output's own verbosity.
    fn write(&self, record: &LogRecord) -> Result<(), Thrown> {
        let formatted = record
            .formatted
            .to_php_string()
            .map_or_default(|s| String::from_utf8_lossy(s.as_bytes()).into_owned());
        let output = self.output().clone();
        if let Some(output) = output {
            output
                .with(|output| {
                    let verbosity = output.get_verbosity();
                    output.write_messages(&[&formatted], false, verbosity)
                })
                .map_err(|e| {
                    Thrown::new(
                        "Symfony\\Component\\Console\\Exception\\RuntimeException",
                        e.to_string(),
                        0,
                    )
                })?;
        }
        Ok(())
    }
}

impl HandlerInterface for ConsoleHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.update_level()
            && self.base.is_handling(record)
            && self.is_handling_channel(&record.channel)
            && (!self.interactive_only || self.input_interactive() == Some(true))
    }

    /// `handle($record)`: `AbstractProcessingHandler::handle()`, then
    /// whether the record stops here.
    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        if !self.is_handling(&record) {
            return Ok(false);
        }

        if self.is_handling(&record) {
            let mut record = self.base.process_record(record)?;
            record.formatted = self.get_formatter()?.format(&record)?;
            self.write(&record)?;
        }

        Ok(!self.get_bubble())
    }

    fn close(&self) -> Result<(), Thrown> {
        self.close_handler();
        Ok(())
    }

    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn as_processable(&self) -> Option<&dyn ProcessableHandlerInterface> {
        Some(self)
    }

    fn as_formattable(&self) -> Option<&dyn FormattableHandlerInterface> {
        Some(self)
    }
}

impl ProcessableHandlerInterface for ConsoleHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for ConsoleHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        self.base.set_formatter(formatter);
        Ok(())
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        self.base.get_formatter(|| Ok(self.get_default_formatter()))
    }
}

impl Callable for ConsoleHandler {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _: &str,
        _: &dyn EventDispatcherInterface,
    ) -> Result<(), symfony_event_dispatcher::Throwable> {
        match method {
            "onCommand" => {
                let event = event.downcast_ref::<ConsoleCommandEvent>().ok_or_else(|| {
                    listener_type_error(CLASS, method, ConsoleCommandEvent::CLASS)
                })?;
                Ok(self.on_command(event)?)
            }
            "onTerminate" => {
                let event = event
                    .downcast_ref::<ConsoleTerminateEvent>()
                    .ok_or_else(|| {
                        listener_type_error(CLASS, method, ConsoleTerminateEvent::CLASS)
                    })?;
                self.on_terminate(event);
                Ok(())
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for ConsoleHandler {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        Self::get_subscribed_events()
    }
}
