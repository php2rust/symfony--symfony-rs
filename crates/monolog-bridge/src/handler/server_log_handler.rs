//! Port of Symfony\Bridge\Monolog\Handler\ServerLogHandler.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/monolog-bridge Handler/ServerLogHandler.php

use std::io::Write;
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use monolog::handler::{
    AbstractHandler, FormattableHandlerInterface, HandlerInterface, ProcessableHandlerInterface,
};
use monolog::{
    JsonSerializableDateTimeImmutable, LevelSpec, LogRecord, SharedFormatter, SharedProcessor,
};
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Key, Thrown, Value, base64};

use crate::formatter::VarDumperFormatter;

/// `Symfony\Bridge\Monolog\Handler\ServerLogHandler`.
pub const CLASS: &str = "Symfony\\Bridge\\Monolog\\Handler\\ServerLogHandler";

/// How long a connection may take. PHP connects asynchronously and does
/// not wait; a short wait keeps logging from blocking on a dead host.
const CONNECT_TIMEOUT: Duration = Duration::from_millis(100);

/// `ServerLogHandler`: each record, serialized and base64-encoded on one
/// line, sent to the `server:log` command's TCP socket.
pub struct ServerLogHandler {
    base: AbstractHandler,
    host: String,
    socket: Mutex<Option<TcpStream>>,
}

impl std::fmt::Debug for ServerLogHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerLogHandler")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

impl ServerLogHandler {
    /// `new ServerLogHandler($host, $level, $bubble)`: a host without a
    /// scheme is `tcp://`.
    ///
    /// # Errors
    ///
    /// `Psr\Log\InvalidArgumentException` for an unknown level.
    pub fn new(host: &str, level: impl Into<LevelSpec>, bubble: bool) -> Result<Self, Thrown> {
        let host = if host.contains("://") {
            host.to_owned()
        } else {
            format!("tcp://{host}")
        };
        Ok(Self {
            base: AbstractHandler::new(level, bubble)?,
            host,
            socket: Mutex::default(),
        })
    }

    fn socket(&self) -> MutexGuard<'_, Option<TcpStream>> {
        self.socket.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `createSocket()`: `None` when the connection fails or the scheme is
    /// not `tcp://`.
    fn create_socket(&self) -> Option<TcpStream> {
        let address = self.host.strip_prefix("tcp://")?;
        let address = address.to_socket_addrs().ok()?.next()?;
        TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).ok()
    }

    /// `write($record)`: a failed write is tried once more on a new
    /// connection (a persistent connection might just be stale).
    fn write(&self, socket: &mut Option<TcpStream>, record: &LogRecord) {
        let record_formatted = Self::format_record(record);
        let Some(stream) = socket.as_mut() else {
            return;
        };
        if stream.write_all(record_formatted.as_bytes()).is_err() {
            // Errors are silenced, as upstream's error handler does.
            let _ = stream.shutdown(Shutdown::Both);
            *socket = self.create_socket();
            if let Some(stream) = socket.as_mut() {
                let _ = stream.write_all(record_formatted.as_bytes());
            }
        }
    }

    /// `getDefaultFormatter()`.
    fn get_default_formatter() -> SharedFormatter {
        Arc::new(VarDumperFormatter::default())
    }

    /// `formatRecord($record)`: the formatted record with its `log_id` and
    /// its date as a string, serialized, base64-encoded, on one line.
    fn format_record(record: &LogRecord) -> String {
        let mut record_formatted = record.formatted.clone();
        if let Value::Array(formatted) = &mut record_formatted {
            for key in ["log_uuid", "uuid", "uid"] {
                if let Some(id) = record.extra.get(&Key::from(key)).filter(|id| !id.is_null()) {
                    formatted.insert("log_id", id.clone());
                    break;
                }
            }
            let date = match formatted.get(&Key::from("datetime")) {
                Some(Value::Object(date)) => date
                    .downcast_ref::<JsonSerializableDateTimeImmutable>()
                    .map(|date| date.format("Y-m-d\\TH:i:s.uP")),
                _ => None,
            };
            if let Some(date) = date {
                formatted.insert("datetime", Value::from(date));
            }
        }
        format!(
            "{}\n",
            base64::encode(serialize(&record_formatted).as_bytes())
        )
    }
}

impl HandlerInterface for ServerLogHandler {
    fn is_handling(&self, record: &LogRecord) -> bool {
        self.base.is_handling(record)
    }

    /// `handle($record)`, with `AbstractProcessingHandler::handle()`: no
    /// connection lets the record go on as the bubbling says.
    fn handle(&self, record: LogRecord) -> Result<bool, Thrown> {
        if !self.is_handling(&record) {
            return Ok(false);
        }
        let mut socket = self.socket();
        if socket.is_none() {
            *socket = self.create_socket();
        }
        if socket.is_none() {
            return Ok(!self.base.get_bubble());
        }

        let mut record = self.base.process_record(record)?;
        record.formatted = self.get_formatter()?.format(&record)?;
        self.write(&mut socket, &record);

        Ok(!self.base.get_bubble())
    }

    fn close(&self) -> Result<(), Thrown> {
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

impl ProcessableHandlerInterface for ServerLogHandler {
    fn push_processor(&self, processor: SharedProcessor) {
        self.base.push_processor(processor);
    }

    fn pop_processor(&self) -> Result<SharedProcessor, Thrown> {
        self.base.pop_processor()
    }
}

impl FormattableHandlerInterface for ServerLogHandler {
    fn set_formatter(&self, formatter: SharedFormatter) -> Result<(), Thrown> {
        self.base.set_formatter(formatter);
        Ok(())
    }

    fn get_formatter(&self) -> Result<SharedFormatter, Thrown> {
        self.base
            .get_formatter(|| Ok(Self::get_default_formatter()))
    }
}
