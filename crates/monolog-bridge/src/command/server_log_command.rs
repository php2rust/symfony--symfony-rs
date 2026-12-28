//! Port of Symfony\Bridge\Monolog\Command\ServerLogCommand.php: the
//! `server:log` command, a log server that shows the records that
//! `ServerLogHandler` sends, as they come.
//!
//! Each line a client sends is a record, `serialize()`d and base64
//! encoded; `unserialize()` may make only `Data` and `Stub` objects. A
//! `--filter` expression is evaluated with the record's keys as its
//! variables. The record goes to a `ConsoleHandler` with a
//! `ConsoleFormatter`, after a coloured block that names the client.
//!
//! Differences:
//! - PHP's client id is the id of the client's stream resource; here the
//!   clients are numbered from 1 in the order they connect. A record with
//!   a `log_id` picks its colour from it, as PHP does.
//! - The handler writes to a buffer with the output's verbosity, decoration
//!   and formatter, which is then copied to the output unchanged, as the
//!   handler holds its output while the command only borrows it.
//! - The record's `datetime`, for the filter, is a
//!   `Monolog\JsonSerializableDateTimeImmutable` object.
//! - PHP serves until the process ends. [`ServerLogCommand::stop_after`]
//!   (Rust only) returns once that many clients have disconnected and no
//!   client is left.
//! - Only `tcp://` hosts are served.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Command/ServerLogCommand.php

use std::fmt::Write as _;
use std::io::{ErrorKind, Read as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use monolog::handler::{FormattableHandlerInterface, HandlerInterface};
use monolog::{JsonSerializableDateTimeImmutable, Level, LogRecord, SharedFormatter};
use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{Shortcut, VALUE_REQUIRED};
use symfony_console::output::output::{
    BufferedOutput, OUTPUT_RAW, OutputInterface, VERBOSITY_DEBUG, VERBOSITY_NORMAL,
};
use symfony_console::output::shared_output::SharedOutputRef;
use symfony_expression_language::application_constants;
use symfony_expression_language::expression_language::ExpressionLanguage;
use symfony_expression_language::syntax_error::Error as ExpressionError;
use symfony_var_dumper::cloner::data::{self, Data};
use symfony_var_dumper::cloner::stub::allow_unserialize;

use crate::formatter::console_formatter::{SIMPLE_DATE, SIMPLE_FORMAT};
use crate::formatter::{ConsoleFormatter, ConsoleFormatterOptions};
use crate::handler::{ConsoleHandler, ConsoleHandlerOptions};

/// `Symfony\Bridge\Monolog\Command\ServerLogCommand`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Command\\ServerLogCommand";

/// `BG_COLOR`.
const BG_COLOR: [&str; 8] = [
    "black", "blue", "cyan", "green", "magenta", "red", "white", "yellow",
];

/// The record date format `ServerLogHandler` writes.
const DATE_FORMAT: &str = "Y-m-d\\TH:i:s.uP";

/// `ServerLogCommand` (`server:log`).
#[derive(Debug, Default)]
pub struct ServerLogCommand {
    stop_after: Option<usize>,
}

impl ServerLogCommand {
    /// `new ServerLogCommand()`.
    ///
    /// # Errors
    ///
    /// What configuring the command threw.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self::default(), None)
    }

    /// The command, serving until `clients` clients have disconnected and
    /// none is left (Rust only: PHP serves until the process ends).
    ///
    /// # Errors
    ///
    /// What configuring the command threw.
    pub fn stop_after(clients: usize) -> Result<Command> {
        Command::with_handler(
            Self {
                stop_after: Some(clients),
            },
            None,
        )
    }
}

/// `new ExpressionLanguage(null, [new ConstantFunctionProvider(['*',
/// '*::*'])])`: the filter can read every constant that
/// [`application_constants`] knows.
fn expression_language() -> Result<ExpressionLanguage> {
    let constants = application_constants::provider().map_err(|e| expression_error(&e))?;
    ExpressionLanguage::with(None, &[&constants]).map_err(|e| expression_error(&e))
}

fn expression_error(error: &ExpressionError) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        error.class().name(),
        error.message().to_string_lossy().into_owned(),
        0,
    ))
}

/// `$input->getOption($name)` as a string.
fn string_option(input: &Input, name: &str) -> Result<String> {
    let value = input.get_option(name)?;
    let text =
        php2rs_compatibility_tools::value::ops::to_string(&value).map_err(ConsoleError::Thrown)?;
    Ok(String::from_utf8_lossy(text.as_bytes()).into_owned())
}

/// The classes `unserialize()` may make: `Data` and `Stub`.
fn classes() -> Classes {
    let mut classes = Classes::new();
    classes.allow_with(
        data::CLASS,
        Arc::new(|properties: PhpArray| {
            let object: Object = Arc::new(
                Data::from_properties(&properties).unwrap_or_else(|| Data::new(Vec::new())),
            );
            object
        }),
    );
    allow_unserialize(&mut classes);
    classes
}

impl CommandHandler for ServerLogCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "server:log",
            Some("Start a log server that displays logs in real time"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.add_option(
            "host",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "The server host",
            Value::from("127.0.0.1:9911"),
            SuggestedValues::None,
        )?;
        command.add_option(
            "format",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "The line format",
            Value::from(SIMPLE_FORMAT),
            SuggestedValues::None,
        )?;
        command.add_option(
            "date-format",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "The date format",
            Value::from(SIMPLE_DATE),
            SuggestedValues::None,
        )?;
        command.add_option(
            "filter",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            "An expression to filter log. Example: \"level > 200 or channel in ['app', 'doctrine']\"",
            Value::Null,
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "<info>%command.name%</info> starts a log server to display in real time the log\n",
            "messages generated by your application:\n",
            "\n",
            "  <info>%command.invocation%</info>\n",
            "\n",
            "To filter the log messages using any ExpressionLanguage compatible expression, use the <info>--filter</> option:\n",
            "\n",
            "<info>%command.invocation% --filter=\"level > 200 or channel in ['app', 'doctrine']\"</info>",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let filter = input.get_option("filter")?;
        let filter = filter
            .is_truthy()
            .then(|| string_option(input, "filter"))
            .transpose()?;
        let el = filter.as_ref().map(|_| expression_language()).transpose()?;

        let buffer = Arc::new(Mutex::new(BufferedOutput::new(
            Some(output.get_verbosity()),
            output.is_decorated(),
            Some(output.get_formatter().clone()),
        )));
        let shared: SharedOutputRef = buffer.clone();
        let handler = ConsoleHandler::new(ConsoleHandlerOptions {
            output: Some(shared),
            bubble: Some(true),
            verbosity_level_map: vec![(VERBOSITY_NORMAL, Level::Debug)],
            ..ConsoleHandlerOptions::default()
        });
        let formatter: SharedFormatter =
            Arc::new(ConsoleFormatter::new(&ConsoleFormatterOptions {
                format: Some(string_option(input, "format")?.replace("\\n", "\n")),
                date_format: Some(string_option(input, "date-format")?),
                colors: Some(output.is_decorated()),
                multiline: Some(VERBOSITY_DEBUG <= output.get_verbosity()),
                ..ConsoleFormatterOptions::default()
            }));
        handler
            .set_formatter(formatter)
            .map_err(ConsoleError::Thrown)?;

        let mut host = string_option(input, "host")?;
        if !host.contains("://") {
            host = format!("tcp://{host}");
        }
        let failed = |reason: String| {
            ConsoleError::Runtime(format!("Server start failed on \"{host}\": {reason}"))
        };
        let address = host
            .strip_prefix("tcp://")
            .ok_or_else(|| failed("only tcp:// hosts are supported 0".to_owned()))?;
        let listener = TcpListener::bind(address)
            .map_err(|e| failed(format!("{e} {}", e.raw_os_error().unwrap_or(0))))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| failed(format!("{e} {}", e.raw_os_error().unwrap_or(0))))?;

        let classes = classes();
        let registry = Registry::default();
        let mut display = |client_id: i64, message: &[u8]| -> Result<()> {
            let decoded = php2rs_compatibility_tools::value::base64::decode(message);
            let record = Unserializer::new(&classes, &registry)
                .unserialize(&decoded)
                .ok()
                .flatten();
            let Some(Value::Array(mut record)) = record else {
                return Ok(());
            };

            if let Some(Value::String(datetime)) = record.get(&Key::from("datetime")).cloned()
                && let Ok(date) = DateTimeImmutable::create_from_format(
                    DATE_FORMAT,
                    &datetime.to_string_lossy(),
                    None,
                )
            {
                record.insert(
                    "datetime",
                    JsonSerializableDateTimeImmutable::from_date(true, date).object(),
                );
            }

            if let (Some(filter), Some(el)) = (&filter, &el) {
                let keep = el
                    .evaluate(filter.as_str(), &record)
                    .map_err(|e| expression_error(&e))?;
                if !keep.is_truthy() {
                    return Ok(());
                }
            }

            display_log(output, &handler, &buffer, client_id, &record)
        };
        serve(&listener, self.stop_after, &mut display)?;
        Ok(0)
    }
}

/// A client and the bytes of its unfinished line.
struct Client {
    id: i64,
    stream: TcpStream,
    pending: Vec<u8>,
}

/// `getLogs($socket)`: each line of each client, with the client's id,
/// until `stop_after` clients have disconnected and none is left. A
/// client's last line without a newline is read when it disconnects, as
/// `fgets()` reads it.
fn serve(
    listener: &TcpListener,
    stop_after: Option<usize>,
    display: &mut impl FnMut(i64, &[u8]) -> Result<()>,
) -> Result<()> {
    let mut clients: Vec<Client> = Vec::new();
    let mut next_id = 1;
    let mut gone = 0;
    loop {
        let mut idle = true;
        while let Ok((stream, _)) = listener.accept() {
            if stream.set_nonblocking(true).is_ok() {
                clients.push(Client {
                    id: next_id,
                    stream,
                    pending: Vec::new(),
                });
                next_id += 1;
            }
        }
        let mut lines = Vec::new();
        clients.retain_mut(|client| {
            let mut buffer = [0_u8; 8192];
            loop {
                match client.stream.read(&mut buffer) {
                    Ok(0) => {
                        if !client.pending.is_empty() {
                            lines.push((client.id, std::mem::take(&mut client.pending)));
                        }
                        gone += 1;
                        return false;
                    }
                    Ok(n) => {
                        idle = false;
                        client
                            .pending
                            .extend_from_slice(buffer.get(..n).unwrap_or_default());
                        while let Some(end) = client.pending.iter().position(|b| *b == b'\n') {
                            let line: Vec<u8> = client.pending.drain(..=end).collect();
                            lines.push((client.id, line));
                        }
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => return true,
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(_) => {
                        gone += 1;
                        return false;
                    }
                }
            }
        });
        for (client_id, line) in lines {
            display(client_id, &line)?;
        }
        if stop_after.is_some_and(|n| gone >= n) && clients.is_empty() {
            return Ok(());
        }
        if idle {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// `(string) $value`, as a scalar argument of `new LogRecord(...)`.
fn text(value: Option<&Value>, argument: &str) -> std::result::Result<String, Thrown> {
    let value = value.cloned().unwrap_or_default();
    match value {
        Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            let text = php2rs_compatibility_tools::value::ops::to_string(&value)?;
            Ok(String::from_utf8_lossy(text.as_bytes()).into_owned())
        }
        other => Err(type_error(argument, "string", &other)),
    }
}

/// The `TypeError` of a `LogRecord` constructor argument.
fn type_error(argument: &str, expected: &str, given: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "Monolog\\LogRecord::__construct(): Argument {argument} must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// `displayLog($output, $clientId, $record)`.
fn display_log(
    output: &mut dyn OutputInterface,
    handler: &ConsoleHandler,
    buffer: &Mutex<BufferedOutput>,
    client_id: i64,
    record: &PhpArray,
) -> Result<()> {
    // `$clientId = unpack('H*', $record['log_id'])[1]`: `% 8` reads the
    // hex digits as a number.
    let client_id = match record.get(&Key::from("log_id")).filter(|v| !v.is_null()) {
        Some(log_id) => {
            let bytes = php2rs_compatibility_tools::value::ops::to_string(log_id)
                .map_err(ConsoleError::Thrown)?;
            let hex = bytes.as_bytes().iter().fold(String::new(), |mut hex, b| {
                let _ = write!(hex, "{b:02x}");
                hex
            });
            Value::from(hex)
        }
        None => Value::Int(client_id),
    };
    let index = php2rs_compatibility_tools::value::ops::modulo(&client_id, &Value::Int(8))
        .map_err(ConsoleError::Thrown)?;
    let color = usize::try_from(php2rs_compatibility_tools::value::ops::to_int(&index))
        .ok()
        .and_then(|i| BG_COLOR.get(i))
        .copied()
        .unwrap_or("black");
    output.write(&format!("<bg={color}> </>"))?;

    let thrown = ConsoleError::Thrown;
    let datetime = record
        .get(&Key::from("datetime"))
        .and_then(JsonSerializableDateTimeImmutable::of)
        .cloned()
        .ok_or_else(|| {
            thrown(type_error(
                "#1 ($datetime)",
                "DateTimeImmutable",
                &record
                    .get(&Key::from("datetime"))
                    .cloned()
                    .unwrap_or_default(),
            ))
        })?;
    let channel = text(record.get(&Key::from("channel")), "#2 ($channel)").map_err(thrown)?;
    let level = record.get(&Key::from("level")).cloned().unwrap_or_default();
    let level = match level {
        Value::Int(level) => Level::from_value(level).map_err(thrown)?,
        other => return Err(thrown(type_error("#1 ($value)", "int", &other))),
    };
    let message = text(record.get(&Key::from("message")), "#4 ($message)").map_err(thrown)?;
    let wrap = |key: &str| {
        let mut data = PhpArray::new();
        data.insert(
            "data",
            record.get(&Key::from(key)).cloned().unwrap_or_default(),
        );
        data
    };
    let record = LogRecord::new(datetime, channel, level, message, wrap("context"))
        .with_extra(wrap("extra"));

    handler.handle(record).map_err(thrown)?;
    let written = buffer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .fetch();
    output.write_messages(&[&written], false, OUTPUT_RAW)
}
