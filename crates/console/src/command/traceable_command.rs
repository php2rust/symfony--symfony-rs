//! Port of Symfony\Component\Console\Command\TraceableCommand.php: a
//! command that runs another one and keeps what the profiler reads of
//! the run (its exit code, duration and memory, its input, output,
//! arguments and options, and the inputs given interactively).
//!
//! The traced command is a [`SharedCommand`]: the [`TraceableCommand`]
//! is a command of its own (with the traced command's name, description,
//! definition and validation setting) whose `run()` runs the traced one,
//! and a [`Trace`] its owner reads. PHP's `__call()` and the getters that
//! forward to the traced command are the traced command's own methods
//! here. Not ported: the stopwatch events of `initialize()`,
//! `interact()`, `execute()` and of the code (PHP's `TraceableCommand`
//! wraps them, but its `run()` calls the traced command's own `run()`,
//! which does not call them); the invokable command's file and line
//! (`$invokableCommandInfo`, read from PHP reflection). The input is kept
//! as its string (`(string) $input`), the output as its verbosity.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Command/TraceableCommand.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_stopwatch::php::Number;
use symfony_stopwatch::{Stopwatch, StopwatchEvent};

use super::command::{Command, CommandHandler};
use super::signalable_command_interface::SignalableCommandInterface;
use crate::application::{ApplicationHandle, SharedCommand};
use crate::exception::Result;
use crate::input::input::Input;
use crate::output::output::OutputInterface;

/// `TraceableCommand::class`.
pub const CLASS: &str = "Symfony\\Component\\Console\\Command\\TraceableCommand";

/// What a [`TraceableCommand`] keeps of a run (PHP's public properties).
#[derive(Debug, Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the flags are PHP's public properties of the same names"
)]
pub struct Trace {
    /// `$exitCode`, once set.
    pub exit_code: Option<i64>,
    /// `$interruptedBySignal`.
    pub interrupted_by_signal: Option<i64>,
    /// `$ignoreValidation`.
    pub ignore_validation: bool,
    /// `$isInteractive`.
    pub is_interactive: bool,
    /// `$duration`: `'n/a'` until a run.
    pub duration: String,
    /// `$maxMemoryUsage`: `'n/a'` until a run.
    pub max_memory_usage: String,
    /// `(string) $input`, once `$input` is set.
    pub input: Option<String>,
    /// `$output->getVerbosity()`, once `$output` is set.
    pub output_verbosity: Option<i64>,
    /// `$arguments`, once set.
    pub arguments: Option<PhpArray>,
    /// `$options`, once set.
    pub options: Option<PhpArray>,
    /// `$interactiveInputs`.
    pub interactive_inputs: PhpArray,
    /// `$handledSignals`.
    pub handled_signals: PhpArray,
}

/// `new TraceableCommand($command, $stopwatch)`.
#[derive(Clone)]
pub struct TraceableCommand {
    /// The traceable command itself, which an application runs.
    shared: SharedCommand,
    /// `$command`: the traced command.
    command: SharedCommand,
    trace: Arc<Mutex<Trace>>,
}

impl std::fmt::Debug for TraceableCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TraceableCommand")
            .field("name", &self.shared.name())
            .finish_non_exhaustive()
    }
}

/// The traceable command's methods.
struct Handler {
    command: SharedCommand,
    stopwatch: Arc<Stopwatch>,
    trace: Arc<Mutex<Trace>>,
    /// The signals of a signalable command.
    signals: Option<Arc<TracedSignals>>,
}

/// `getSubscribedSignals()` and `handleSignal()`: the traced command's,
/// which is busy with its run when a signal comes.
struct TracedSignals {
    signalable: Arc<dyn SignalableCommandInterface>,
    name: String,
    stopwatch: Arc<Stopwatch>,
    trace: Arc<Mutex<Trace>>,
}

impl SignalableCommandInterface for TracedSignals {
    fn get_subscribed_signals(&self) -> Result<Vec<i64>> {
        self.signalable.get_subscribed_signals()
    }

    fn handle_signal(&self, signal: i64, previous_exit_code: Option<i64>) -> Result<Option<i64>> {
        let event = self
            .stopwatch
            .start(&format!("{}.handle_signal", self.name), None);

        let exit = self.signalable.handle_signal(signal, previous_exit_code)?;

        let _ = event.stop();

        let mut trace = lock(&self.trace);
        let key = Key::Int(signal);
        let handled = trace.handled_signals.get(&key).and_then(Value::as_array);
        let field = |name: &str| {
            handled
                .and_then(|handled| handled.get(&Key::from(name)))
                .cloned()
                .unwrap_or(Value::Int(0))
        };
        let times = php2rs_compatibility_tools::value::ops::to_int(&field("handled")) + 1;
        let duration = add(&field("duration"), last_duration(&event));
        let memory = php2rs_compatibility_tools::value::ops::to_int(&field("memory"))
            .max(event.get_memory() >> 20);
        trace.handled_signals.insert(
            key,
            Value::Array(php_array![
                "handled" => times,
                "duration" => duration,
                "memory" => memory,
            ]),
        );
        Ok(exit)
    }
}

/// `$event->getLastPeriod()->getDuration()`.
fn last_duration(event: &StopwatchEvent) -> Number {
    event
        .get_last_period()
        .map_or_else(|| event.get_duration(), |period| period.get_duration())
}

/// `$total + $number`.
fn add(total: &Value, number: Number) -> Value {
    match (total, number) {
        (Value::Int(total), Number::Int(number)) => Value::Int(total + number),
        (total, number) => {
            Value::Float(php2rs_compatibility_tools::value::ops::to_float(total) + number.as_f64())
        }
    }
}

fn lock(trace: &Mutex<Trace>) -> MutexGuard<'_, Trace> {
    trace.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$number . ''`.
fn number_string(number: Number) -> String {
    let value = match number {
        Number::Int(i) => Value::Int(i),
        Number::Float(f) => Value::Float(f),
    };
    php2rs_compatibility_tools::value::ops::to_string(&value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}

impl CommandHandler for Handler {
    fn class(&self) -> &str {
        CLASS
    }

    fn is_enabled(&self, _command: &Command) -> bool {
        self.command.lock().is_enabled()
    }

    fn signalable(&self) -> Option<Arc<dyn SignalableCommandInterface>> {
        self.signals
            .clone()
            .map(|signals| signals as Arc<dyn SignalableCommandInterface>)
    }

    /// `setApplication($application)`: the traced command's.
    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.command.lock().set_application(application.cloned());
    }

    fn run(
        &mut self,
        command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Option<Result<i64>> {
        Some(self.trace_run(command, input, output))
    }
}

impl Handler {
    /// `run($input, $output)`.
    fn trace_run(
        &self,
        command: &Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        {
            let mut trace = lock(&self.trace);
            trace.input = Some(input.to_php_string());
            trace.output_verbosity = Some(output.get_verbosity());
        }
        let initial_arguments = input.get_arguments();
        let initial_options = input.get_options();
        let name = command.get_name().unwrap_or_default().to_owned();
        let event = self.stopwatch.start(&name, Some("command"));

        let result = self.command.lock().run(input, output);

        let _ = event.stop();
        if output.has_error_output() && output.is_debug() {
            let line = event.to_string();
            if let Some(error_output) = output.get_error_output() {
                error_output.writeln(&line)?;
            }
        }

        let mut trace = lock(&self.trace);
        if let Ok(exit_code) = &result {
            trace.exit_code = Some(*exit_code);
        }
        trace.duration = format!("{} ms", number_string(last_duration(&event)));
        trace.max_memory_usage = format!("{} MiB", event.get_memory() >> 20);
        trace.input = Some(input.to_php_string());
        let arguments = input.get_arguments();
        let options = input.get_options();
        let native = self.command.lock().get_native_definition().clone();
        for argument in native.get_arguments() {
            let name = argument.get_name();
            let key = Key::from(name);
            let value = arguments.get(&key).cloned().unwrap_or_default();
            if initial_arguments
                .get(&key)
                .is_some_and(|initial| initial.identical(&value))
            {
                continue;
            }
            trace.interactive_inputs.insert(key, value);
        }
        for option in native.get_options() {
            let name = option.get_name();
            let key = Key::from(name);
            let value = options.get(&key).cloned().unwrap_or_default();
            if initial_options
                .get(&key)
                .is_some_and(|initial| initial.identical(&value))
            {
                continue;
            }
            trace
                .interactive_inputs
                .insert(Key::from(format!("--{name}").as_str()), value);
        }
        trace.arguments = Some(arguments);
        trace.options = Some(options);
        trace.is_interactive = trace.is_interactive || !trace.interactive_inputs.is_empty();

        result
    }
}

impl TraceableCommand {
    /// `new TraceableCommand($command, $stopwatch)`: a lazy command is
    /// its real command.
    ///
    /// # Errors
    ///
    /// What making a lazy command's real command or naming the command
    /// throws.
    pub fn new(command: &SharedCommand, stopwatch: Arc<Stopwatch>) -> Result<Self> {
        let command = command.get_command()?;
        let (name, description, definition, process_title, ignore_validation) = {
            let inner = command.lock();
            (
                inner.get_name().map(str::to_owned),
                inner.get_description().to_owned(),
                inner.get_native_definition().clone(),
                inner.get_process_title().map(str::to_owned),
                inner.ignores_validation_errors(),
            )
        };
        let trace = Arc::new(Mutex::new(Trace {
            ignore_validation,
            duration: "n/a".to_owned(),
            max_memory_usage: "n/a".to_owned(),
            ..Trace::default()
        }));
        let signals = command.lock().signalable().map(|signalable| {
            Arc::new(TracedSignals {
                signalable,
                name: name.clone().unwrap_or_default(),
                stopwatch: Arc::clone(&stopwatch),
                trace: Arc::clone(&trace),
            })
        });
        let handler = Handler {
            command: command.clone(),
            stopwatch,
            trace: Arc::clone(&trace),
            signals,
        };
        let mut traceable = Command::with_handler(handler, name.as_deref())?;
        traceable.set_description(&description);
        traceable.set_definition(definition);
        if let Some(title) = process_title {
            traceable.set_process_title(&title);
        }
        if ignore_validation {
            traceable.ignore_validation_errors();
        }
        let application = command.lock().get_application().cloned();
        if let Some(application) = application {
            traceable.set_application(Some(application));
        }
        Ok(Self {
            shared: SharedCommand::new(traceable),
            command,
            trace,
        })
    }

    /// The traceable command, which an application or a tester runs.
    pub fn shared(&self) -> &SharedCommand {
        &self.shared
    }

    /// `$command`: the traced command.
    pub fn command(&self) -> &SharedCommand {
        &self.command
    }

    /// What the runs gave.
    pub fn trace(&self) -> MutexGuard<'_, Trace> {
        lock(&self.trace)
    }

    /// `ignoreValidationErrors()`: on the traced command too.
    pub fn ignore_validation_errors(&self) {
        lock(&self.trace).ignore_validation = true;
        self.command.lock().ignore_validation_errors();
        self.shared.lock().ignore_validation_errors();
    }
}
