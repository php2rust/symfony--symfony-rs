//! Port of Symfony\Bridge\Monolog\Formatter\ConsoleFormatter.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Formatter/ConsoleFormatter.php
//!
//! The dumper writes into a buffer the formatter reads after each dump:
//! upstream's `php://memory` stream (multiline: each line indented, with a
//! newline) or its `echoLine()` callable (one line: the lines joined
//! as they are).

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use monolog::formatter::FormatterInterface;
use monolog::{Level, LogRecord};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_console::formatter::output_formatter::OutputFormatter;
use symfony_var_dumper::{
    CliDumper, ClonerInterface, Data, DataDumperInterface, Output, VarCloner, caster,
};

use crate::php;

/// `Symfony\Bridge\Monolog\Formatter\ConsoleFormatter`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Formatter\\ConsoleFormatter";

/// `ConsoleFormatter::SIMPLE_FORMAT`.
pub const SIMPLE_FORMAT: &str = "%datetime% %start_tag%%level_name%%end_tag% <comment>[%channel%]</> %message%%context%%extra%\n";

/// `ConsoleFormatter::SIMPLE_DATE`.
pub const SIMPLE_DATE: &str = "H:i:s";

/// `LEVEL_COLOR_MAP`.
const fn level_color(level: Level) -> &'static str {
    match level {
        Level::Debug => "fg=white",
        Level::Info => "fg=green",
        Level::Notice => "fg=blue",
        Level::Warning => "fg=cyan",
        Level::Error => "fg=yellow",
        Level::Critical | Level::Alert => "fg=red",
        Level::Emergency => "fg=white;bg=red",
    }
}

/// The constructor's `$options`: a `None` keeps the default (or the value
/// of the options it is laid over, see [`ConsoleFormatterOptions::replace`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConsoleFormatterOptions {
    /// `format`.
    pub format: Option<String>,
    /// `date_format`.
    pub date_format: Option<String>,
    /// `colors`.
    pub colors: Option<bool>,
    /// `multiline`.
    pub multiline: Option<bool>,
    /// `level_name_format`.
    pub level_name_format: Option<String>,
    /// `ignore_empty_context_and_extra`.
    pub ignore_empty_context_and_extra: Option<bool>,
}

impl ConsoleFormatterOptions {
    /// `array_replace($this, $other)`.
    #[must_use]
    pub fn replace(self, other: &Self) -> Self {
        Self {
            format: other.format.clone().or(self.format),
            date_format: other.date_format.clone().or(self.date_format),
            colors: other.colors.or(self.colors),
            multiline: other.multiline.or(self.multiline),
            level_name_format: other.level_name_format.clone().or(self.level_name_format),
            ignore_empty_context_and_extra: other
                .ignore_empty_context_and_extra
                .or(self.ignore_empty_context_and_extra),
        }
    }
}

/// The options with their defaults.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "the upstream option flags")]
struct Options {
    format: String,
    date_format: String,
    colors: bool,
    multiline: bool,
    level_name_format: String,
    ignore_empty_context_and_extra: bool,
}

/// The cloner, the dumper and the buffer the dumper writes to.
struct Dumping {
    cloner: VarCloner,
    dumper: CliDumper,
    buffer: Arc<Mutex<Vec<u8>>>,
}

/// `ConsoleFormatter`.
pub struct ConsoleFormatter {
    options: Options,
    dumping: Mutex<Dumping>,
}

impl std::fmt::Debug for ConsoleFormatter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConsoleFormatter")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl Default for ConsoleFormatter {
    fn default() -> Self {
        Self::new(&ConsoleFormatterOptions::default())
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ConsoleFormatter {
    /// `new ConsoleFormatter($options)`.
    pub fn new(options: &ConsoleFormatterOptions) -> Self {
        let options = Options {
            format: options
                .format
                .clone()
                .unwrap_or_else(|| SIMPLE_FORMAT.to_owned()),
            date_format: options
                .date_format
                .clone()
                .unwrap_or_else(|| SIMPLE_DATE.to_owned()),
            colors: options.colors.unwrap_or(true),
            multiline: options.multiline.unwrap_or(false),
            level_name_format: options
                .level_name_format
                .clone()
                .unwrap_or_else(|| "%-9s".to_owned()),
            ignore_empty_context_and_extra: options.ignore_empty_context_and_extra.unwrap_or(true),
        };

        let multiline = options.multiline;
        let mut cloner = VarCloner::new(None);
        cloner.add_casters([(
            "*".to_owned(),
            caster(move |v, a, s, is_nested, _filter| {
                Ok(cast_object(multiline, v, a, s, is_nested))
            }),
        )]);

        let buffer = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&buffer);
        let output = if multiline {
            // php://memory: each line indented, with a newline.
            Output::Callable(Box::new(
                move |line: &[u8], depth: i64, indent_pad: &[u8]| {
                    if let Ok(depth) = usize::try_from(depth) {
                        let mut buffer = lock(&sink);
                        buffer.extend_from_slice(&indent_pad.repeat(depth));
                        buffer.extend_from_slice(line);
                        buffer.push(b'\n');
                    }
                },
            ))
        } else {
            // echoLine(): the line as it is.
            Output::Callable(Box::new(
                move |line: &[u8], depth: i64, _indent_pad: &[u8]| {
                    if depth != -1 {
                        lock(&sink).extend_from_slice(line);
                    }
                },
            ))
        };
        let dumper = CliDumper::new(
            Some(output),
            None,
            CliDumper::DUMP_LIGHT_ARRAY | CliDumper::DUMP_COMMA_SEPARATOR,
        );

        Self {
            options,
            dumping: Mutex::new(Dumping {
                cloner,
                dumper,
                buffer,
            }),
        }
    }

    /// `format($record)`: the formatted line.
    ///
    /// # Errors
    ///
    /// What dumping the context throws.
    pub fn format_record(&self, record: &LogRecord) -> Result<String, Thrown> {
        let record = self.replace_place_holder(record)?;
        let separator = if self.options.multiline { "\n" } else { " " };

        let context = if !self.options.ignore_empty_context_and_extra || !record.context.is_empty()
        {
            format!(
                "{separator}{}",
                OutputFormatter::escape(
                    &self.dump_data(&Value::Array(record.context.clone()), None)?
                )
            )
        } else {
            String::new()
        };

        let extra = if !self.options.ignore_empty_context_and_extra || !record.extra.is_empty() {
            format!(
                "{separator}{}",
                OutputFormatter::escape(
                    &self.dump_data(&Value::Array(record.extra.clone()), None)?
                )
            )
        } else {
            String::new()
        };

        let level_name = php::sprintf_s(&self.options.level_name_format, record.level.get_name())
            .ok_or_else(|| {
            Thrown::new(
                "ValueError",
                "Unknown format specifier in the level name format",
                0,
            )
        })?;

        Ok(php::strtr(
            &self.options.format,
            &[
                (
                    "%datetime%".to_owned(),
                    record.datetime.format(&self.options.date_format),
                ),
                (
                    "%start_tag%".to_owned(),
                    format!("<{}>", level_color(record.level)),
                ),
                ("%level_name%".to_owned(), level_name),
                ("%end_tag%".to_owned(), "</>".to_owned()),
                ("%channel%".to_owned(), escape(&record.channel)),
                ("%message%".to_owned(), record.message.clone()),
                ("%context%".to_owned(), context),
                ("%extra%".to_owned(), extra),
            ],
        ))
    }

    /// `replacePlaceHolder($record)`: the message escaped, and each
    /// `{key}` of the context replaced by its value in `<comment>`.
    fn replace_place_holder(&self, record: &LogRecord) -> Result<LogRecord, Thrown> {
        let mut record = record.clone();
        if !record.message.contains('{') {
            record.message = escape(&record.message);
            return Ok(record);
        }

        // NUL bytes delimit the placeholders matched in the raw message and are removed from the rest of it.
        let mut replacements = vec![("\0".to_owned(), String::new())];
        let mut values = Vec::new();
        for (k, v) in record.context.iter() {
            // Remove quotes added by the dumper around string.
            let dumped = self.dump_data(v, Some(false))?;
            let v = OutputFormatter::escape(php::unquote(&dumped));
            replacements.push((
                format!("{{{}}}", String::from_utf8_lossy(&k.bytes())),
                format!("\0{}\0", values.len()),
            ));
            values.push(format!("<comment>{v}</>"));
        }

        record.message = php::strtr(&record.message, &replacements)
            .split('\0')
            .enumerate()
            .map(|(i, part)| {
                if i % 2 == 0 {
                    escape(part)
                } else {
                    part.parse()
                        .ok()
                        .and_then(|value: usize| values.get(value).cloned())
                        .unwrap_or_default()
                }
            })
            .collect();
        Ok(record)
    }

    /// `dumpData($data, $colors)`.
    fn dump_data(&self, data: &Value, colors: Option<bool>) -> Result<String, Thrown> {
        let mut dumping = lock(&self.dumping);
        let Dumping {
            cloner,
            dumper,
            buffer,
        } = &mut *dumping;

        dumper.set_colors(colors.unwrap_or(self.options.colors));

        let nested = match data {
            Value::Array(array) => array.get(&Key::from("data")).and_then(as_data),
            _ => None,
        };
        let data = match (nested, as_data(data)) {
            (Some(data), _) | (None, Some(data)) => data,
            (None, None) => cloner.clone_var(data),
        };

        let data = data.with_ref_handles(false);
        dumper.dump(&data, false)?;
        let dump = std::mem::take(&mut *lock(buffer));
        Ok(php::rtrim(&String::from_utf8_lossy(&dump)).to_owned())
    }
}

/// The `Data` a value is, when it is one.
fn as_data(value: &Value) -> Option<Data> {
    match value {
        Value::Object(object) => {
            let any: &dyn Any = object.as_ref();
            any.downcast_ref::<Data>().cloned()
        }
        _ => None,
    }
}

/// `castObject($v, $a, $s, $isNested)`: on one line, nested objects
/// (but dates) are cut.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the caster signature plus the multiline flag"
)]
fn cast_object(
    multiline: bool,
    v: &Value,
    a: PhpArray,
    s: &mut symfony_var_dumper::Stub,
    is_nested: bool,
) -> PhpArray {
    if multiline {
        return a;
    }

    let is_date = matches!(v, Value::Object(o) if o.instance_of("DateTimeInterface"));
    if is_nested && !is_date {
        s.cut = -1;
        return PhpArray::new();
    }

    a
}

/// `escape($value)`: without control characters (C0 but tab and line
/// feed, DEL, and C1 in UTF-8), with the console markup escaped.
fn escape(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut kept = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0xc2 && bytes.get(i + 1).is_some_and(|n| (0x80..=0x9f).contains(n)) {
            i += 2;
            continue;
        }
        if matches!(b, 0x00..=0x08 | 0x0B..=0x1F | 0x7F) {
            i += 1;
            continue;
        }
        kept.push(b);
        i += 1;
    }
    OutputFormatter::escape(&String::from_utf8_lossy(&kept))
}

impl FormatterInterface for ConsoleFormatter {
    fn format(&self, record: &LogRecord) -> Result<Value, Thrown> {
        self.format_record(record).map(Value::from)
    }

    fn format_batch(&self, records: &[LogRecord]) -> Result<Value, Thrown> {
        let mut formatted = PhpArray::new();
        for (i, record) in (0_i64..).zip(records) {
            formatted.insert(Key::Int(i), self.format(record)?);
        }
        Ok(Value::Array(formatted))
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}
