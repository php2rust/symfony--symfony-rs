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
//! An event made with [`EventOutput::shared`] holds a shared output
//! instead: listeners write to it at once, and a listener may keep it
//! after the dispatch (`ConsoleHandler` of symfony/monolog-bridge writes
//! the command's log records to it).
//!
//! Upstream: none

use std::sync::PoisonError;

use crate::exception::Result;
use crate::formatter::output_formatter::OutputFormatter;
use crate::output::output::OutputInterface;
use crate::output::shared_output::SharedOutputRef;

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
    /// `getErrorOutput()` of a `ConsoleOutputInterface`.
    error: Option<Box<Self>>,
    /// The output itself, when the caller shares it.
    shared: Option<SharedOutputRef>,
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
            error: output.get_error_output().map(|e| Box::new(Self::of(e))),
            shared: None,
        }
    }

    /// The shared `output` itself: what listeners write and change goes to
    /// it at once, and nothing is recorded. `get_formatter()` gives a copy
    /// of its formatter.
    pub fn shared(output: SharedOutputRef) -> Self {
        let mut event_output =
            Self::of(&mut *output.lock().unwrap_or_else(PoisonError::into_inner));
        event_output.shared = Some(output);
        // SharedOutput::error_output_of() gives the error output of a
        // shared output.
        event_output.error = None;
        event_output
    }

    /// The shared output, for an event made with [`EventOutput::shared`]:
    /// the object PHP's `$event->getOutput()` gives, which a listener may
    /// keep.
    pub fn shared_output(&self) -> Option<SharedOutputRef> {
        self.shared.clone()
    }

    /// Runs `f` on the shared output, if there is one.
    fn with_shared<R>(&self, f: impl FnOnce(&mut dyn OutputInterface) -> R) -> Option<R> {
        self.shared
            .as_ref()
            .map(|output| f(&mut *output.lock().unwrap_or_else(PoisonError::into_inner)))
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
            error: self.error.as_mut().map(|error| Box::new(error.take())),
            shared: self.shared.clone(),
        }
    }

    /// Applies what the listeners wrote and changed to `output`, then what
    /// they wrote and changed to its error output.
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
        if let Some(error) = self.error
            && let Some(output) = output.get_error_output()
        {
            error.replay(output)?;
        }
        Ok(())
    }
}

impl OutputInterface for EventOutput {
    fn write_messages(&mut self, messages: &[&str], newline: bool, options: i64) -> Result<()> {
        if let Some(result) =
            self.with_shared(|output| output.write_messages(messages, newline, options))
        {
            return result;
        }
        self.changes.push(Change::Write {
            messages: messages.iter().map(|m| (*m).to_owned()).collect(),
            newline,
            options,
        });
        Ok(())
    }

    fn set_verbosity(&mut self, level: i64) {
        self.verbosity = level;
        if self
            .with_shared(|output| output.set_verbosity(level))
            .is_none()
        {
            self.changes.push(Change::Verbosity(level));
        }
    }

    fn get_verbosity(&self) -> i64 {
        self.with_shared(|output| output.get_verbosity())
            .unwrap_or(self.verbosity)
    }

    fn set_decorated(&mut self, decorated: bool) {
        self.formatter.set_decorated(decorated);
        if self
            .with_shared(|output| output.set_decorated(decorated))
            .is_none()
        {
            self.changes.push(Change::Decorated(decorated));
        }
    }

    fn is_decorated(&self) -> bool {
        self.with_shared(|output| output.is_decorated())
            .unwrap_or_else(|| self.formatter.is_decorated())
    }

    fn set_formatter(&mut self, formatter: OutputFormatter) {
        self.formatter = formatter.clone();
        let shared = formatter.clone();
        if self
            .with_shared(move |output| output.set_formatter(shared))
            .is_none()
        {
            self.changes.push(Change::Formatter(formatter));
        }
    }

    fn get_formatter(&mut self) -> &mut OutputFormatter {
        &mut self.formatter
    }

    fn get_error_output(&mut self) -> Option<&mut dyn OutputInterface> {
        self.error.as_deref_mut().map(|error| error as _)
    }

    fn has_error_output(&self) -> bool {
        self.with_shared(|output| output.has_error_output())
            .unwrap_or_else(|| self.error.is_some())
    }
}
