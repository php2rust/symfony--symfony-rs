//! Port of Symfony\Component\Console\DataCollector\CommandDataCollector.php:
//! what a profiled command's [`CliRequest`] tells of its run (the
//! command, exit code, duration and memory, verbosity, arguments and
//! options, and the inputs given interactively).
//!
//! The collector reads the request as a handle ([`collect_handle`]), as
//! a `CliRequest` is known by its handle. There are no PHP objects for
//! the command, the input, the output and the helpers: `command` is the
//! dump of an object of the traced command's class (no properties),
//! `input` the dump of the input's string, `output` the dump of its
//! verbosity, `helper_set` the dumps of the helpers' names by name.
//! `getCommand()` gives the executor (`Class::execute`) with no file and
//! line: PHP reads them by reflection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console DataCollector/CommandDataCollector.php
//!
//! [`collect_handle`]: DataCollectorInterface::collect_handle

use std::any::Any;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_console::output::output::{
    VERBOSITY_DEBUG, VERBOSITY_QUIET, VERBOSITY_SILENT, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use symfony_console::signal_registry::signal_map::SignalMap;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_var_dumper::Data;

use super::cli_request;
use crate::data_collector::{DataCollector, DataCollectorInterface};
use crate::exception::Throwable;
use crate::profiler::ProfiledCollector;
use crate::profiler::collector::optional_string;
use crate::template_getters;

/// `CommandDataCollector::class`.
pub const CLASS: &str = "Symfony\\Component\\Console\\DataCollector\\CommandDataCollector";

/// `CommandDataCollector` (`@final`).
#[derive(Debug, Clone, Default)]
pub struct CommandDataCollector {
    /// `DataCollector`'s `$data`.
    pub base: DataCollector,
}

impl CommandDataCollector {
    /// `new CommandDataCollector()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The collector `unserialize()` gives from its `__serialize()` data.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new();
        collector.base.unserialize(data);
        collector
    }

    fn data(&self, name: &str) -> Option<&Value> {
        self.base.data.as_array()?.get(&Key::from(name))
    }

    fn array(&self, name: &str) -> PhpArray {
        self.data(name)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    }

    fn string(&self, name: &str) -> String {
        self.data(name)
            .and_then(Value::to_php_string)
            .map_or_default(|s| s.to_string_lossy().into_owned())
    }

    /// `getDuration()`.
    pub fn get_duration(&self) -> String {
        self.string("duration")
    }

    /// `getMaxMemoryUsage()`.
    pub fn get_max_memory_usage(&self) -> String {
        self.string("max_memory_usage")
    }

    /// `getVerbosityLevel()`.
    pub fn get_verbosity_level(&self) -> String {
        self.string("verbosity_level")
    }

    /// `getInteractive()`.
    pub fn get_interactive(&self) -> bool {
        self.data("interactive").is_some_and(Value::is_truthy)
    }

    /// `getValidateInput()`.
    pub fn get_validate_input(&self) -> bool {
        self.data("validate_input").is_some_and(Value::is_truthy)
    }

    /// `getEnabled()`.
    pub fn get_enabled(&self) -> bool {
        self.data("enabled").is_some_and(Value::is_truthy)
    }

    /// `getVisible()`.
    pub fn get_visible(&self) -> bool {
        self.data("visible").is_some_and(Value::is_truthy)
    }

    /// `getArguments()`: `Data` values by name.
    pub fn get_arguments(&self) -> PhpArray {
        self.array("arguments")
    }

    /// `getOptions()`: `Data` values by name.
    pub fn get_options(&self) -> PhpArray {
        self.array("options")
    }

    /// `getApplicationInputs()`: `Data` values by name.
    pub fn get_application_inputs(&self) -> PhpArray {
        self.array("application_inputs")
    }

    /// `getInteractiveInputs()`: `Data` values by name.
    pub fn get_interactive_inputs(&self) -> PhpArray {
        self.array("interactive_inputs")
    }

    /// `getHelperSet()`: `Data` values by name.
    pub fn get_helper_set(&self) -> PhpArray {
        self.array("helper_set")
    }

    /// `getSignalable()`: the subscribed signals, as `SIGINT (2)`.
    pub fn get_signalable(&self) -> Vec<String> {
        self.array("signalable")
            .values()
            .map(|signal| signal_label(php2rs_compatibility_tools::value::ops::to_int(signal)))
            .collect()
    }

    /// `getHandledSignals()`: how many times each signal was handled, with
    /// the duration and the memory, by `SIGINT (2)`.
    pub fn get_handled_signals(&self) -> PhpArray {
        self.array("handled_signals")
            .iter()
            .map(|(signal, handled)| {
                let signal = match signal {
                    Key::Int(signal) => *signal,
                    Key::Str(_) => 0,
                };
                (Key::from(signal_label(signal).as_str()), handled.clone())
            })
            .collect()
    }

    /// `getInterruptedBySignal()`.
    pub fn get_interrupted_by_signal(&self) -> Option<String> {
        self.data("interrupted_by_signal")
            .filter(|signal| !signal.is_null())
            .map(|signal| signal_label(php2rs_compatibility_tools::value::ops::to_int(signal)))
    }

    /// `getCommand()`: `executor` (or `class`, for a command without an
    /// `execute()` of its own), `file` and `line`.
    pub fn get_command(&self) -> PhpArray {
        if let Some(Value::Array(command)) = self.data("command") {
            return command.clone();
        }
        let class = self
            .data("command")
            .and_then(Data::from_value)
            .and_then(Data::get_type)
            .unwrap_or_default();
        php_array!["executor" => format!("{class}::execute"), "file" => "", "line" => 0]
    }

    /// `getInput()`.
    pub fn get_input(&self) -> Value {
        self.data("input").cloned().unwrap_or_default()
    }

    /// `getOutput()`.
    pub fn get_output(&self) -> Value {
        self.data("output").cloned().unwrap_or_default()
    }

    /// The cloned `inputs` of the command; those the application defines go
    /// to `application_inputs`, with `prefix` before their name.
    fn command_inputs(
        &mut self,
        inputs: Option<&PhpArray>,
        is_defined: impl Fn(&str) -> bool,
        prefix: &str,
        application_inputs: &mut PhpArray,
    ) -> PhpArray {
        let mut own = PhpArray::new();
        for (name, value) in inputs.iter().flat_map(|inputs| inputs.iter()) {
            let text = String::from_utf8_lossy(&name.bytes()).into_owned();
            let cloned = self.base.clone_var(value).to_value();
            if !is_defined(&text) {
                own.insert(name.clone(), cloned);
            } else if prefix.is_empty() {
                application_inputs.insert(name.clone(), cloned);
            } else {
                application_inputs.insert(Key::from(format!("{prefix}{text}").as_str()), cloned);
            }
        }
        own
    }

    fn collect_cli(&mut self, cli: &cli_request::CliRequest) {
        let command = &cli.command;
        let traced = command.command().clone();
        let (class, enabled, signalable, application) = {
            let traced = traced.lock();
            (
                traced.class().to_owned(),
                traced.is_enabled(),
                traced.get_subscribed_signals().unwrap_or_default(),
                traced.get_application().cloned(),
            )
        };
        let visible = !command.shared().is_hidden();
        let helper_set = application
            .as_ref()
            .map(symfony_console::application::ApplicationHandle::get_helper_set);
        let base_definition = application.as_ref().and_then(|a| a.get_definition().ok());
        let trace = command.trace().clone();

        let clone = |base: &mut DataCollector, value: &Value| base.clone_var(value).to_value();
        let mut data = PhpArray::new();
        let command_object = Value::new_object(GenericObject::new(class, PhpArray::new()));
        data.insert("command", clone(&mut self.base, &command_object));
        data.insert("exit_code", trace.exit_code.map_or(Value::Null, Value::Int));
        data.insert(
            "interrupted_by_signal",
            trace.interrupted_by_signal.map_or(Value::Null, Value::Int),
        );
        data.insert("duration", Value::from(trace.duration.as_str()));
        data.insert(
            "max_memory_usage",
            Value::from(trace.max_memory_usage.as_str()),
        );
        data.insert(
            "verbosity_level",
            Value::from(verbosity_level(trace.output_verbosity)),
        );
        data.insert("interactive", Value::Bool(trace.is_interactive));
        data.insert("validate_input", Value::Bool(!trace.ignore_validation));
        data.insert("enabled", Value::Bool(enabled));
        data.insert("visible", Value::Bool(visible));
        let input = Value::from(trace.input.clone().unwrap_or_default().as_str());
        data.insert("input", clone(&mut self.base, &input));
        let output = trace.output_verbosity.map_or(Value::Null, Value::Int);
        data.insert("output", clone(&mut self.base, &output));
        let interactive_inputs: PhpArray = trace
            .interactive_inputs
            .iter()
            .map(|(key, value)| (key.clone(), clone(&mut self.base, value)))
            .collect();
        data.insert("interactive_inputs", Value::Array(interactive_inputs));
        data.insert(
            "signalable",
            Value::Array(PhpArray::list(signalable.into_iter().map(Value::Int))),
        );
        data.insert(
            "handled_signals",
            Value::Array(trace.handled_signals.clone()),
        );
        let helpers: PhpArray = helper_set
            .iter()
            .flat_map(|set| {
                set.iter()
                    .map(|(name, _)| (Key::from(name), Value::from(name)))
                    .collect::<Vec<_>>()
            })
            .map(|(key, value)| (key, clone(&mut self.base, &value)))
            .collect();
        data.insert("helper_set", Value::Array(helpers));

        let mut application_inputs = PhpArray::new();
        let arguments = self.command_inputs(
            trace.arguments.as_ref(),
            |name| {
                base_definition
                    .as_ref()
                    .is_some_and(|d| d.has_argument(name))
            },
            "",
            &mut application_inputs,
        );
        let options = self.command_inputs(
            trace.options.as_ref(),
            |name| base_definition.as_ref().is_some_and(|d| d.has_option(name)),
            "--",
            &mut application_inputs,
        );
        if !application_inputs.is_empty() {
            data.insert("application_inputs", Value::Array(application_inputs));
        }
        if !arguments.is_empty() {
            data.insert("arguments", Value::Array(arguments));
        }
        if !options.is_empty() {
            data.insert("options", Value::Array(options));
        }
        self.base.data = Value::Array(data);
    }
}

impl DataCollectorInterface for CommandDataCollector {
    /// A plain request is not a `CliRequest`: nothing is collected.
    fn collect(&mut self, _request: &Request, _response: &Response, _: Option<&Throwable>) {}

    fn collect_handle(
        &mut self,
        request: &RequestHandle,
        _response: &mut Response,
        _exception: Option<&Throwable>,
    ) {
        if let Some(cli) = cli_request::of(request) {
            self.collect_cli(&cli);
        }
    }

    fn get_name(&self) -> String {
        "command".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
    }
}

impl ProfiledCollector for CommandDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    template_getters! { self, _arguments;
        "getCommand" => Value::Array(self.get_command()),
        "getInterruptedBySignal" => optional_string(self.get_interrupted_by_signal()),
        "getDuration" => Value::from(self.get_duration().as_str()),
        "getMaxMemoryUsage" => Value::from(self.get_max_memory_usage().as_str()),
        "getVerbosityLevel" => Value::from(self.get_verbosity_level().as_str()),
        "getInteractive" => Value::Bool(self.get_interactive()),
        "getValidateInput" => Value::Bool(self.get_validate_input()),
        "getEnabled" => Value::Bool(self.get_enabled()),
        "getVisible" => Value::Bool(self.get_visible()),
        "getInput" => self.get_input(),
        "getOutput" => self.get_output(),
        "getArguments" => Value::Array(self.get_arguments()),
        "getOptions" => Value::Array(self.get_options()),
        "getApplicationInputs" => Value::Array(self.get_application_inputs()),
        "getInteractiveInputs" => Value::Array(self.get_interactive_inputs()),
        "getSignalable" => Value::Array(PhpArray::list(
            self.get_signalable()
                .iter()
                .map(|signal| Value::from(signal.as_str())),
        )),
        "getHandledSignals" => Value::Array(self.get_handled_signals()),
        "getHelperSet" => Value::Array(self.get_helper_set()),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// `sprintf('%s (%d)', SignalMap::getSignalName($signal), $signal)`.
fn signal_label(signal: i64) -> String {
    format!(
        "{} ({signal})",
        SignalMap::get_signal_name(signal).unwrap_or_default()
    )
}

/// The verbosity level's name, as PHP's `match` in `collect()` gives it.
const fn verbosity_level(verbosity: Option<i64>) -> &'static str {
    match verbosity {
        Some(VERBOSITY_SILENT) => "silent",
        Some(VERBOSITY_QUIET) => "quiet",
        Some(VERBOSITY_VERBOSE) => "verbose",
        Some(VERBOSITY_VERY_VERBOSE) => "very verbose",
        Some(VERBOSITY_DEBUG) => "debug",
        _ => "normal",
    }
}
