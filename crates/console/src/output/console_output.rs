//! Port of Symfony\Component\Console\Output\ConsoleOutput.php and
//! ConsoleOutputInterface.php: standard output, with a second output for
//! errors.
//!
//! The streams are `STDOUT` and `STDERR` (`new()`), or the writers a
//! caller gives (`with_streams()`; `ApplicationTester` writes to memory).
//! `stream_isatty()` is `IsTerminal` for the standard streams. The
//! standard stream is a [`SharedStream`], so that the sections that
//! `section()` makes write to it too. Not ported: the OS/400 check
//! (`php://output`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Output/ConsoleOutput.php Output/ConsoleOutputInterface.php

use std::io::{IsTerminal, Write};
use std::sync::{Arc, Mutex, PoisonError};

use super::console_section_output::{ConsoleSectionOutput, Sections, SharedStream};
use super::output::{OutputInterface, StreamOutput, VERBOSITY_NORMAL};
use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;

/// A writer for `ConsoleOutput`'s stream.
pub type BoxedWriter = Box<dyn Write + Send>;

/// The standard stream: one PHP resource, written by the output and by
/// its sections.
pub struct SharedWriter(SharedStream);

impl Write for SharedWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .flush()
    }
}

/// `ConsoleOutput`.
pub struct ConsoleOutput {
    stdout: StreamOutput<SharedWriter>,
    stream: SharedStream,
    stderr: Box<dyn OutputInterface + Send>,
    /// `$consoleSectionOutputs`.
    sections: Sections,
}

impl Default for ConsoleOutput {
    fn default() -> Self {
        Self::new(VERBOSITY_NORMAL, None, None)
    }
}

impl ConsoleOutput {
    /// `new ConsoleOutput($verbosity, $decorated, $formatter)`.
    pub fn new(
        verbosity: i64,
        decorated: Option<bool>,
        formatter: Option<OutputFormatter>,
    ) -> Self {
        let stdout_tty = std::io::stdout().is_terminal();
        let stderr_tty = std::io::stderr().is_terminal();
        Self::with_streams(
            (Box::new(std::io::stdout()), stdout_tty),
            (Box::new(std::io::stderr()), stderr_tty),
            verbosity,
            decorated,
            formatter,
        )
    }

    /// `new ConsoleOutput(...)` over other streams, each with whether it
    /// is a terminal.
    pub fn with_streams(
        stdout: (BoxedWriter, bool),
        stderr: (BoxedWriter, bool),
        verbosity: i64,
        decorated: Option<bool>,
        formatter: Option<OutputFormatter>,
    ) -> Self {
        // stderr gets its own formatter: decoration is held by the formatter, so a shared one
        // would force both streams to the same state instead of detecting each independently
        let stderr_formatter = formatter.clone();
        let stream: SharedStream = Arc::new(Mutex::new(stdout.0));
        Self {
            stdout: StreamOutput::new(
                SharedWriter(Arc::clone(&stream)),
                stdout.1,
                verbosity,
                decorated,
                formatter,
            ),
            stream,
            sections: Sections::default(),
            stderr: Box::new(StreamOutput::new(
                stderr.0,
                stderr.1,
                verbosity,
                decorated,
                stderr_formatter,
            )),
        }
    }

    /// `getErrorOutput()`.
    pub fn error_output(&mut self) -> &mut (dyn OutputInterface + Send) {
        &mut *self.stderr
    }

    /// `setErrorOutput($error)`.
    pub fn set_error_output(&mut self, error: Box<dyn OutputInterface + Send>) {
        self.stderr = error;
    }

    /// `getStream()`.
    pub fn get_stream(&self) -> SharedStream {
        Arc::clone(&self.stream)
    }

    /// `section()`: a new section of the standard stream.
    pub fn section(&mut self) -> ConsoleSectionOutput {
        let formatter = self.get_formatter().clone();
        ConsoleSectionOutput::new(
            Arc::clone(&self.stream),
            &self.sections,
            self.get_verbosity(),
            self.is_decorated(),
            formatter,
        )
    }
}

impl OutputInterface for ConsoleOutput {
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()> {
        self.stdout.write_messages(messages, newline, options)
    }

    fn write_raw(&mut self, bytes: &[u8]) -> Result<()> {
        self.stdout.write_raw(bytes)
    }

    fn set_verbosity(&mut self, level: i64) {
        self.stdout.set_verbosity(level);
        self.stderr.set_verbosity(level);
    }

    fn get_verbosity(&self) -> i64 {
        self.stdout.get_verbosity()
    }

    fn set_decorated(&mut self, decorated: bool) {
        self.stdout.set_decorated(decorated);
        self.stderr.set_decorated(decorated);
    }

    fn is_decorated(&self) -> bool {
        self.stdout.is_decorated()
    }

    fn set_formatter(&mut self, formatter: OutputFormatter) {
        self.stdout.set_formatter(formatter.clone());
        self.stderr.set_formatter(formatter);
    }

    fn get_formatter(&mut self) -> &mut OutputFormatter {
        self.stdout.get_formatter()
    }

    fn get_error_output(&mut self) -> Option<&mut dyn OutputInterface> {
        Some(&mut *self.stderr)
    }

    fn is_terminal(&self) -> bool {
        self.stdout.is_tty()
    }

    fn has_error_output(&self) -> bool {
        true
    }

    fn section(&mut self) -> Result<Option<ConsoleSectionOutput>> {
        Ok(Some(Self::section(self)))
    }

    fn split_error_output(
        &mut self,
    ) -> Option<(&mut dyn OutputInterface, &mut dyn OutputInterface)> {
        Some((&mut self.stdout, &mut *self.stderr))
    }
}
