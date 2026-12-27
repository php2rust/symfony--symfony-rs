//! Port of Symfony\Component\Console\Output\TestOutput.php and the
//! `CombinedOutput` it uses: an output whose standard and error streams
//! are in memory, and a third stream, the display, that gets what both
//! receive, in order.
//!
//! Each stream writer of the underlying [`ConsoleOutput`] writes its
//! formatted bytes to its own memory stream and to the display one, as
//! `CombinedOutput` writes a message to two `StreamOutput`s with the same
//! verbosity, decoration and formatter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Output/TestOutput.php Output/CombinedOutput.php

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use super::console_output::ConsoleOutput;
use super::console_section_output::ConsoleSectionOutput;
use super::output::OutputInterface;
use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;

/// A `php://memory` stream that is read after the run.
#[derive(Debug, Clone, Default)]
pub struct MemoryStream(Arc<Mutex<Vec<u8>>>);

impl MemoryStream {
    /// `rewind()` and `stream_get_contents()`.
    pub fn contents(&self) -> Vec<u8> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Write for MemoryStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A stream and the display stream, written together.
struct Combined(MemoryStream, MemoryStream);

impl Write for Combined {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write_all(buf)?;
        self.1.write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `TestOutput`.
pub struct TestOutput {
    console: ConsoleOutput,
    output: MemoryStream,
    error_output: MemoryStream,
    display: MemoryStream,
}

impl std::fmt::Debug for TestOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestOutput").finish_non_exhaustive()
    }
}

impl TestOutput {
    /// `new TestOutput($decorated, $verbosity, $formatter)`.
    pub fn new(decorated: bool, verbosity: i64, formatter: Option<OutputFormatter>) -> Self {
        let (output, error_output, display) = (
            MemoryStream::default(),
            MemoryStream::default(),
            MemoryStream::default(),
        );
        let console = ConsoleOutput::with_streams(
            (Box::new(Combined(output.clone(), display.clone())), false),
            (
                Box::new(Combined(error_output.clone(), display.clone())),
                false,
            ),
            verbosity,
            Some(decorated),
            Some(formatter.unwrap_or_default()),
        );
        Self {
            console,
            output,
            error_output,
            display,
        }
    }

    /// `getOutputContents()`.
    pub fn get_output_contents(&self) -> String {
        String::from_utf8_lossy(&self.output.contents()).into_owned()
    }

    /// `getErrorOutputContents()`.
    pub fn get_error_output_contents(&self) -> String {
        String::from_utf8_lossy(&self.error_output.contents()).into_owned()
    }

    /// `getDisplayContents()`.
    pub fn get_display_contents(&self) -> String {
        String::from_utf8_lossy(&self.display.contents()).into_owned()
    }
}

impl OutputInterface for TestOutput {
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()> {
        self.console.write_messages(messages, newline, options)
    }

    fn write_raw(&mut self, bytes: &[u8]) -> Result<()> {
        self.console.write_raw(bytes)
    }

    /// `setVerbosity()`: upstream throws a `LogicException` (`TestOutput`
    /// does not support modifying the verbosity); the trait's setter
    /// cannot fail, so the verbosity stays as it is.
    fn set_verbosity(&mut self, _level: i64) {}

    fn get_verbosity(&self) -> i64 {
        self.console.get_verbosity()
    }

    /// `setDecorated()`: see [`Self::set_verbosity`].
    fn set_decorated(&mut self, _decorated: bool) {}

    fn is_decorated(&self) -> bool {
        self.console.is_decorated()
    }

    /// `setFormatter()`: see [`Self::set_verbosity`].
    fn set_formatter(&mut self, _formatter: OutputFormatter) {}

    fn get_formatter(&mut self) -> &mut OutputFormatter {
        self.console.get_formatter()
    }

    fn get_error_output(&mut self) -> Option<&mut dyn OutputInterface> {
        self.console.get_error_output()
    }

    fn has_error_output(&self) -> bool {
        true
    }

    /// `section()`: a section that writes to the same buffers as the output
    /// itself. A decorated section erases lines with ANSI escape sequences,
    /// which the buffers record; an undecorated one appends.
    fn section(&mut self) -> Result<Option<ConsoleSectionOutput>> {
        Ok(Some(self.console.section()))
    }

    fn split_error_output(
        &mut self,
    ) -> Option<(&mut dyn OutputInterface, &mut dyn OutputInterface)> {
        self.console.split_error_output()
    }
}
