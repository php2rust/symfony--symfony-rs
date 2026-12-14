//! The output a console event holds while it is dispatched.
//!
//! PHP's event holds the application's output object, and a listener
//! writes to it at once. A Rust event is `'static` (the dispatcher takes
//! `&mut dyn EventObject`), so it cannot borrow the caller's output.
//! `EventOutput` takes the output's state (verbosity, decoration and a
//! copy of the formatter), records what listeners write and change, and
//! `replay()` applies that to the real output after the dispatch, in the
//! same order. Nothing else writes during a dispatch, so the result is
//! the same. A change a listener makes to the formatter's styles stays in
//! the copy (only `setFormatter()` is replayed).
//!
//! Upstream: none

use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;
use crate::output::output::OutputInterface;

#[derive(Clone)]
enum Change {
    Write {
        messages: Vec<String>,
        newline: bool,
        options: i64,
    },
    Verbosity(i64),
    Decorated(bool),
    Formatter(OutputFormatter),
}

/// What a listener sees as `$event->getOutput()`.
#[derive(Clone)]
pub struct EventOutput {
    verbosity: i64,
    formatter: OutputFormatter,
    changes: Vec<Change>,
}

impl EventOutput {
    /// The state of `output`, with nothing recorded yet.
    pub fn of(output: &mut dyn OutputInterface) -> Self {
        let mut formatter = output.get_formatter().clone();
        formatter.set_decorated(output.is_decorated());
        Self {
            verbosity: output.get_verbosity(),
            formatter,
            changes: Vec::new(),
        }
    }

    /// What was recorded so far, leaving this one with the same state
    /// and nothing recorded (an event dispatched more than once: a
    /// signal's).
    #[must_use]
    pub fn take(&mut self) -> Self {
        Self {
            verbosity: self.verbosity,
            formatter: self.formatter.clone(),
            changes: std::mem::take(&mut self.changes),
        }
    }

    /// Applies what the listeners wrote and changed to `output`.
    pub fn replay(self, output: &mut dyn OutputInterface) -> Result<()> {
        for change in self.changes {
            match change {
                Change::Write {
                    messages,
                    newline,
                    options,
                } => {
                    let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
                    output.write_messages(&messages, newline, options)?;
                }
                Change::Verbosity(level) => output.set_verbosity(level),
                Change::Decorated(decorated) => output.set_decorated(decorated),
                Change::Formatter(formatter) => output.set_formatter(formatter),
            }
        }
        Ok(())
    }
}

impl OutputInterface for EventOutput {
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()> {
        self.changes.push(Change::Write {
            messages: messages.iter().map(|m| (*m).to_owned()).collect(),
            newline,
            options,
        });
        Ok(())
    }

    fn set_verbosity(&mut self, level: i64) {
        self.verbosity = level;
        self.changes.push(Change::Verbosity(level));
    }

    fn get_verbosity(&self) -> i64 {
        self.verbosity
    }

    fn set_decorated(&mut self, decorated: bool) {
        self.formatter.set_decorated(decorated);
        self.changes.push(Change::Decorated(decorated));
    }

    fn is_decorated(&self) -> bool {
        self.formatter.is_decorated()
    }

    fn set_formatter(&mut self, formatter: OutputFormatter) {
        self.formatter = formatter.clone();
        self.changes.push(Change::Formatter(formatter));
    }

    fn get_formatter(&mut self) -> &mut OutputFormatter {
        &mut self.formatter
    }
}
