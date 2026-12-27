//! Port of Symfony\Component\Console\Output\Output.php,
//! OutputInterface.php, StreamOutput.php and BufferedOutput.php.
//!
//! `Output<S>` is the abstract class; `S` is its `doWrite()`: a buffer
//! (`BufferedOutput`) or a stream (`StreamOutput`). `PHP_EOL` is `"\n"`, as
//! on Linux. Whether a stream is a terminal is given by the caller
//! (`stream_isatty()`), since a Rust writer cannot tell.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Output/Output.php Output/OutputInterface.php Output/StreamOutput.php Output/BufferedOutput.php

use std::io::{ErrorKind, Write};
use std::thread;
use std::time::Duration;

use crate::env::{getenv, server};
use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;
use crate::php::strip_tags;
use crate::style::symfony_style::StyleInterface;

pub const VERBOSITY_SILENT: i64 = 8;
pub const VERBOSITY_QUIET: i64 = 16;
pub const VERBOSITY_NORMAL: i64 = 32;
pub const VERBOSITY_VERBOSE: i64 = 64;
pub const VERBOSITY_VERY_VERBOSE: i64 = 128;
pub const VERBOSITY_DEBUG: i64 = 256;

pub const OUTPUT_NORMAL: i64 = 1;
pub const OUTPUT_RAW: i64 = 2;
pub const OUTPUT_PLAIN: i64 = 4;

/// The verbosity in `$options`: `$verbosities & $options ?:
/// self::VERBOSITY_NORMAL`.
pub(crate) fn message_verbosity(options: i64) -> i64 {
    let verbosities = VERBOSITY_QUIET
        | VERBOSITY_NORMAL
        | VERBOSITY_VERBOSE
        | VERBOSITY_VERY_VERBOSE
        | VERBOSITY_DEBUG;
    match verbosities & options {
        0 => VERBOSITY_NORMAL,
        verbosity => verbosity,
    }
}

/// `OutputInterface`.
pub trait OutputInterface {
    /// `write($messages, $newline, $options)`.
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()>;

    fn write(&mut self, message: &str) -> Result<()> {
        self.write_messages(&[message], false, OUTPUT_NORMAL)
    }

    /// `write($messages, $newline, $options)` with an iterable of messages
    /// (a generator): the messages are not read when the verbosity in
    /// `options` discards them.
    fn write_iterable(
        &mut self,
        messages: &mut dyn Iterator<Item = String>,
        newline: bool,
        options: i64,
    ) -> Result<()> {
        if message_verbosity(options) > self.get_verbosity() {
            return Ok(());
        }
        let messages: Vec<String> = messages.collect();
        let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
        self.write_messages(&messages, newline, options)
    }

    fn writeln(&mut self, message: &str) -> Result<()> {
        self.write_messages(&[message], true, OUTPUT_NORMAL)
    }

    /// `write($bytes, false, self::OUTPUT_RAW)` for a message that can be
    /// no text: an output over a stream or a buffer writes it byte for
    /// byte, any other one replaces what is not UTF-8.
    ///
    /// # Errors
    ///
    /// What [`Self::write_messages`] gives.
    fn write_raw(&mut self, bytes: &[u8]) -> Result<()> {
        self.write_messages(&[&String::from_utf8_lossy(bytes)], false, OUTPUT_RAW)
    }

    fn set_verbosity(&mut self, level: i64);
    fn get_verbosity(&self) -> i64;
    fn set_decorated(&mut self, decorated: bool);
    fn is_decorated(&self) -> bool;
    fn set_formatter(&mut self, formatter: OutputFormatter);
    fn get_formatter(&mut self) -> &mut OutputFormatter;

    /// `$output instanceof ConsoleSectionOutput`.
    fn as_section(&mut self) -> Option<&mut super::console_section_output::ConsoleSectionOutput> {
        None
    }

    fn is_silent(&self) -> bool {
        self.get_verbosity() == VERBOSITY_SILENT
    }
    fn is_quiet(&self) -> bool {
        self.get_verbosity() == VERBOSITY_QUIET
    }
    fn is_verbose(&self) -> bool {
        VERBOSITY_VERBOSE <= self.get_verbosity()
    }
    fn is_very_verbose(&self) -> bool {
        VERBOSITY_VERY_VERBOSE <= self.get_verbosity()
    }
    fn is_debug(&self) -> bool {
        VERBOSITY_DEBUG <= self.get_verbosity()
    }

    /// `$output instanceof SymfonyStyle`: the output as a style, for
    /// what only a style can write.
    fn as_symfony_style(&mut self) -> Option<&mut dyn StyleInterface> {
        None
    }

    /// `$output instanceof ConsoleOutputInterface ? $output->getErrorOutput()`:
    /// the output for errors, when this output has one.
    fn get_error_output(&mut self) -> Option<&mut dyn OutputInterface> {
        None
    }

    /// `$output instanceof ConsoleOutputInterface ? $output->section()`:
    /// a new section, when this output is a `ConsoleOutputInterface`.
    fn section(&mut self) -> Result<Option<super::console_section_output::ConsoleSectionOutput>> {
        Ok(None)
    }

    /// `$output instanceof StreamOutput && stream_isatty($output->getStream())`.
    fn is_terminal(&self) -> bool {
        false
    }

    /// `$output instanceof ConsoleOutputInterface`: whether
    /// [`get_error_output`](Self::get_error_output) gives an output.
    fn has_error_output(&self) -> bool {
        false
    }

    /// The output itself and its error output, both at once, when this
    /// output has an error output (what a command that keeps `$io` and
    /// `$io->getErrorStyle()` side by side writes to).
    fn split_error_output(
        &mut self,
    ) -> Option<(&mut dyn OutputInterface, &mut dyn OutputInterface)> {
        None
    }
}

/// `doWrite($message, $newline)`.
pub trait Sink {
    fn do_write(&mut self, message: &str, newline: bool);

    /// `doWrite($message, false)` for a message that can be no text.
    fn do_write_raw(&mut self, bytes: &[u8]) {
        self.do_write(&String::from_utf8_lossy(bytes), false);
    }

    /// Whether the output is a `StreamOutput` of a terminal.
    fn is_terminal(&self) -> bool {
        false
    }
}

/// `abstract class Output`.
#[derive(Debug)]
pub struct Output<S> {
    verbosity: i64,
    formatter: OutputFormatter,
    sink: S,
}

impl<S: Sink> Output<S> {
    /// `__construct($verbosity, $decorated, $formatter)`.
    pub fn with_sink(
        sink: S,
        verbosity: Option<i64>,
        decorated: bool,
        formatter: Option<OutputFormatter>,
    ) -> Self {
        let mut formatter = formatter.unwrap_or_default();
        formatter.set_decorated(decorated);
        Self {
            verbosity: verbosity.unwrap_or(VERBOSITY_NORMAL),
            formatter,
            sink,
        }
    }

    pub fn sink(&self) -> &S {
        &self.sink
    }

    pub fn sink_mut(&mut self) -> &mut S {
        &mut self.sink
    }
}

impl<S: Sink> Output<S> {
    /// What `write($messages, $newline, $options)` passes to
    /// `doWrite()`: the messages, formatted as `$options` asks, or none
    /// when the verbosity is too high (for a subclass that overrides
    /// `doWrite()`).
    ///
    /// # Errors
    ///
    /// What the formatter throws.
    pub fn format_messages(&mut self, messages: &[&str], options: i64) -> Result<Vec<String>> {
        let types = OUTPUT_NORMAL | OUTPUT_RAW | OUTPUT_PLAIN;
        let kind = match types & options {
            0 => OUTPUT_NORMAL,
            t => t,
        };
        let verbosities = VERBOSITY_QUIET
            | VERBOSITY_NORMAL
            | VERBOSITY_VERBOSE
            | VERBOSITY_VERY_VERBOSE
            | VERBOSITY_DEBUG;
        let verbosity = match verbosities & options {
            0 => VERBOSITY_NORMAL,
            v => v,
        };
        if verbosity > self.verbosity {
            return Ok(Vec::new());
        }
        let mut formatted = Vec::with_capacity(messages.len());
        for message in messages {
            // switch ($type): a combination of types matches no case and is
            // written unformatted.
            formatted.push(match kind {
                OUTPUT_NORMAL => self.formatter.format(Some(message))?,
                OUTPUT_PLAIN => strip_tags(&self.formatter.format(Some(message))?),
                _ => (*message).to_owned(),
            });
        }
        Ok(formatted)
    }
}

impl<S: Sink> OutputInterface for Output<S> {
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()> {
        for message in self.format_messages(messages, options)? {
            self.sink.do_write(&message, newline);
        }
        Ok(())
    }

    fn write_raw(&mut self, bytes: &[u8]) -> Result<()> {
        if VERBOSITY_NORMAL <= self.verbosity {
            self.sink.do_write_raw(bytes);
        }
        Ok(())
    }

    fn set_verbosity(&mut self, level: i64) {
        self.verbosity = level;
    }
    fn get_verbosity(&self) -> i64 {
        self.verbosity
    }
    fn set_decorated(&mut self, decorated: bool) {
        self.formatter.set_decorated(decorated);
    }
    fn is_decorated(&self) -> bool {
        self.formatter.is_decorated()
    }
    fn set_formatter(&mut self, formatter: OutputFormatter) {
        self.formatter = formatter;
    }
    fn get_formatter(&mut self) -> &mut OutputFormatter {
        &mut self.formatter
    }
    fn is_terminal(&self) -> bool {
        self.sink.is_terminal()
    }
}

/// `BufferedOutput`'s buffer.
#[derive(Debug, Default)]
pub struct Buffer(Vec<u8>);

impl Sink for Buffer {
    fn do_write(&mut self, message: &str, newline: bool) {
        self.0.extend_from_slice(message.as_bytes());
        if newline {
            self.0.push(b'\n');
        }
    }

    fn do_write_raw(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

pub type BufferedOutput = Output<Buffer>;

impl BufferedOutput {
    /// `new BufferedOutput($verbosity, $decorated, $formatter)`.
    pub fn new(
        verbosity: Option<i64>,
        decorated: bool,
        formatter: Option<OutputFormatter>,
    ) -> Self {
        Self::with_sink(Buffer::default(), verbosity, decorated, formatter)
    }

    /// `fetch()`: the buffer, emptied. What is not UTF-8 is replaced:
    /// [`Self::fetch_bytes`] keeps it.
    pub fn fetch(&mut self) -> String {
        String::from_utf8(self.fetch_bytes())
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
    }

    /// `fetch()`, byte for byte.
    pub fn fetch_bytes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.sink.0)
    }
}

/// `StreamOutput`'s stream, and whether it is a terminal.
#[derive(Debug)]
pub struct Stream<W> {
    stream: W,
    is_tty: bool,
}

impl<W: Write> Sink for Stream<W> {
    fn do_write(&mut self, message: &str, newline: bool) {
        write_message(&mut self.stream, message, newline);
    }

    fn do_write_raw(&mut self, bytes: &[u8]) {
        write_bytes(&mut self.stream, bytes);
    }

    fn is_terminal(&self) -> bool {
        self.is_tty
    }
}

/// `StreamOutput::doWrite($message, $newline)`: a failed write is silent.
pub(super) fn write_message(stream: &mut dyn Write, message: &str, newline: bool) {
    let mut message = message.as_bytes().to_vec();
    if newline {
        message.push(b'\n');
    }
    write_bytes(stream, &message);
}

fn write_bytes(stream: &mut dyn Write, mut rest: &[u8]) {
    while !rest.is_empty() {
        match stream.write(rest) {
            Ok(0) => break,
            Ok(written) => rest = &rest[written..],
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            // A non-blocking stream accepts only what fits in its buffer, so wait until it can accept the rest
            // (PHP waits in stream_select(), which a `Write` does not offer)
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(1));
            }
            Err(_) => break,
        }
    }
    let _ = stream.flush();
}

pub type StreamOutput<W> = Output<Stream<W>>;

impl<W: Write> StreamOutput<W> {
    /// `new StreamOutput($stream, $verbosity, $decorated, $formatter)`;
    /// `is_tty` is `stream_isatty($stream)`.
    pub fn new(
        stream: W,
        is_tty: bool,
        verbosity: i64,
        decorated: Option<bool>,
        formatter: Option<OutputFormatter>,
    ) -> Self {
        let decorated = decorated.unwrap_or_else(|| has_color_support(is_tty));
        Self::with_sink(
            Stream { stream, is_tty },
            Some(verbosity),
            decorated,
            formatter,
        )
    }

    pub fn get_stream(&mut self) -> &mut W {
        &mut self.sink.stream
    }

    pub fn is_tty(&self) -> bool {
        self.sink.is_tty
    }
}

/// `hasColorSupport()`, as on Linux.
pub fn has_color_support(is_tty: bool) -> bool {
    let first_char = |name: &str| {
        server(name)
            .or_else(|| getenv(name))
            .is_some_and(|v| !v.is_empty())
    };
    // Follow https://no-color.org/
    if first_char("NO_COLOR") {
        return false;
    }
    // Follow https://force-color.org/
    if first_char("FORCE_COLOR") {
        return true;
    }
    let msystem = getenv("MSYSTEM").unwrap_or_default().to_uppercase();
    if !is_tty && !matches!(msystem.as_str(), "MINGW32" | "MINGW64") {
        return false;
    }
    if getenv("TERM_PROGRAM").as_deref() == Some("Hyper")
        || getenv("COLORTERM").is_some()
        || getenv("ANSICON").is_some()
        || getenv("ConEmuANSI").as_deref() == Some("ON")
    {
        return true;
    }
    let term = getenv("TERM").unwrap_or_default();
    if term == "dumb" {
        return false;
    }
    supports_color_term(&term)
}

/// `/^((screen|xterm|vt100|vt220|putty|rxvt|ansi|cygwin|linux).*)|(.*-256(color)?(-bce)?)$/`.
fn supports_color_term(term: &str) -> bool {
    const PREFIXES: [&str; 9] = [
        "screen", "xterm", "vt100", "vt220", "putty", "rxvt", "ansi", "cygwin", "linux",
    ];
    if PREFIXES.iter().any(|p| term.starts_with(p)) {
        return true;
    }
    // `$` also matches before a final newline.
    let term = term.trim_suffix('\n');
    ["-256", "-256color", "-256-bce", "-256color-bce"]
        .iter()
        .any(|s| term.ends_with(s))
}
