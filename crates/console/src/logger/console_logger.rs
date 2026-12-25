//! Port of Symfony\Component\Console\Logger\ConsoleLogger.php: a PSR-3
//! logger that writes to a console output.
//!
//! The level is psr-log's closed `LogLevel` enum, so the
//! `InvalidArgumentException` for an unknown level cannot occur. The
//! output is shared ([`SharedOutputRef`]), as the PHP object is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Logger/ConsoleLogger.php

use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::date as php_date;
use php2rs_compatibility_tools::value::Value;
use psr_log::{Context, ContextValue, LogLevel, LoggerInterface};

use crate::formatter::output_formatter::OutputFormatter;
use crate::output::output::{
    OutputInterface, VERBOSITY_DEBUG, VERBOSITY_NORMAL, VERBOSITY_VERBOSE, VERBOSITY_VERY_VERBOSE,
};
use crate::output::shared_output::SharedOutputRef;

/// `DateTimeInterface::RFC3339`.
const RFC3339: &str = "Y-m-d\\TH:i:sP";

/// `ConsoleLogger`.
pub struct ConsoleLogger {
    output: SharedOutputRef,
    verbosity_level_map: Vec<(LogLevel, i64)>,
    format_level_map: Vec<(LogLevel, String)>,
    errored: AtomicBool,
}

impl std::fmt::Debug for ConsoleLogger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConsoleLogger")
            .field("verbosity_level_map", &self.verbosity_level_map)
            .field("format_level_map", &self.format_level_map)
            .field("errored", &self.errored)
            .finish_non_exhaustive()
    }
}

impl ConsoleLogger {
    pub const INFO: &'static str = "info";
    pub const ERROR: &'static str = "error";

    /// `new ConsoleLogger($output, $verbosityLevelMap, $formatLevelMap)`:
    /// the maps given win over the defaults.
    pub fn new(
        output: SharedOutputRef,
        verbosity_level_map: &[(LogLevel, i64)],
        format_level_map: &[(LogLevel, &str)],
    ) -> Self {
        let verbosity_level_map = LogLevel::ALL
            .iter()
            .map(|&level| {
                let given = verbosity_level_map.iter().find(|(l, _)| *l == level);
                (
                    level,
                    given.map_or_else(|| default_verbosity(level), |&(_, v)| v),
                )
            })
            .collect();
        let format_level_map = LogLevel::ALL
            .iter()
            .map(|&level| {
                let given = format_level_map.iter().find(|(l, _)| *l == level);
                (
                    level,
                    given
                        .map_or_else(|| default_format(level), |&(_, f)| f)
                        .to_owned(),
                )
            })
            .collect();
        Self {
            output,
            verbosity_level_map,
            format_level_map,
            errored: AtomicBool::new(false),
        }
    }

    /// `hasErrored()`: whether any message was logged at an error level.
    pub fn has_errored(&self) -> bool {
        self.errored.load(Ordering::Relaxed)
    }

    fn verbosity(&self, level: LogLevel) -> i64 {
        self.verbosity_level_map
            .iter()
            .find(|(l, _)| *l == level)
            .map_or(VERBOSITY_NORMAL, |&(_, v)| v)
    }

    fn format(&self, level: LogLevel) -> &str {
        self.format_level_map
            .iter()
            .find(|(l, _)| *l == level)
            .map_or(Self::INFO, |(_, f)| f.as_str())
    }
}

/// The default `$verbosityLevelMap`.
const fn default_verbosity(level: LogLevel) -> i64 {
    match level {
        LogLevel::Emergency
        | LogLevel::Alert
        | LogLevel::Critical
        | LogLevel::Error
        | LogLevel::Warning => VERBOSITY_NORMAL,
        LogLevel::Notice => VERBOSITY_VERBOSE,
        LogLevel::Info => VERBOSITY_VERY_VERBOSE,
        LogLevel::Debug => VERBOSITY_DEBUG,
    }
}

/// The default `$formatLevelMap`.
const fn default_format(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Emergency | LogLevel::Alert | LogLevel::Critical | LogLevel::Error => {
            ConsoleLogger::ERROR
        }
        LogLevel::Warning | LogLevel::Notice | LogLevel::Info | LogLevel::Debug => {
            ConsoleLogger::INFO
        }
    }
}

impl LoggerInterface for ConsoleLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let format = self.format(level);
        let verbosity = self.verbosity(level);

        let mut output = self.output.lock().unwrap_or_else(PoisonError::into_inner);

        // Write to the error output if necessary and available
        if Self::ERROR == format {
            self.errored.store(true, Ordering::Relaxed);
            if output.has_error_output()
                && let Some(error_output) = output.get_error_output()
            {
                write_line(error_output, format, level, verbosity, message, &context);
                return;
            }
        }

        write_line(&mut *output, format, level, verbosity, message, &context);
    }
}

/// The end of `log()`, on the output it chose.
fn write_line(
    output: &mut dyn OutputInterface,
    format: &str,
    level: LogLevel,
    verbosity: i64,
    message: &str,
    context: &Context,
) {
    // the if condition check isn't necessary -- it's the same one that $output will do internally anyway.
    // We only do it for efficiency here as the message formatting is relatively expensive.
    if output.get_verbosity() >= verbosity {
        let line = format!(
            "<{format}>[{level}] {}</{format}>",
            OutputFormatter::escape_trailing_backslash(&interpolate(message, context))
        );
        // LoggerInterface::log() returns nothing: a formatter error is
        // lost, as an output's write error would be.
        let _ = output.write_messages(&[&line], true, verbosity);
    }
}

/// `interpolate($message, $context)`: context values into the message
/// placeholders.
fn interpolate(message: &str, context: &Context) -> String {
    if !message.contains('{') {
        return message.to_owned();
    }

    let replacements: Vec<(String, String)> = context
        .iter()
        .map(|(key, value)| (format!("{{{key}}}"), replacement(value)))
        .collect();

    strtr(message, &replacements)
}

/// What a context value replaces its placeholder with.
fn replacement(value: &ContextValue) -> String {
    match value {
        ContextValue::String(s) => s.clone(),
        // a Throwable is Stringable
        ContextValue::Exception(e) => e.to_string(),
        ContextValue::Value(value) => {
            if !matches!(value, Value::Resource(_))
                && let Some(string) = value.to_php_string_or_stringable()
            {
                return string.to_string_lossy().into_owned();
            }
            if let Some(date) = php_date::object::date_of(value) {
                return date.format(RFC3339);
            }
            match value {
                Value::Object(object) => format!("[object {}]", object.class()),
                Value::Array(_) => "[array]".to_owned(),
                _ => "[resource]".to_owned(),
            }
        }
    }
}

/// `strtr($string, $replacements)`: at each position, the longest key
/// that matches is replaced; replaced text is not searched again.
fn strtr(string: &str, replacements: &[(String, String)]) -> String {
    let mut out = String::with_capacity(string.len());
    let mut rest = string;
    while !rest.is_empty() {
        let found = replacements
            .iter()
            .filter(|(key, _)| !key.is_empty() && rest.starts_with(key.as_str()))
            .max_by_key(|(key, _)| key.len());
        if let Some((key, value)) = found {
            out.push_str(value);
            rest = &rest[key.len()..];
        } else {
            let mut chars = rest.chars();
            if let Some(c) = chars.next() {
                out.push(c);
            }
            rest = chars.as_str();
        }
    }
    out
}
