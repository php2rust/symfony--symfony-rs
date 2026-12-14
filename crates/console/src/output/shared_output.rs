//! An output that several writers hold at once, as PHP objects share one
//! `OutputInterface` instance: a progress bar keeps its output while the
//! command (or other bars) write to the same output.
//!
//! PHP's `if ($output instanceof ConsoleOutputInterface) { $output =
//! $output->getErrorOutput(); }` is kept as a flag: [`SharedOutput::with`]
//! then gives the error output.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use super::output::OutputInterface;

/// The shared output.
pub type SharedOutputRef = Arc<Mutex<dyn OutputInterface + Send>>;

/// An output held by more than one writer.
#[derive(Clone)]
pub struct SharedOutput {
    output: SharedOutputRef,
    /// Write to `getErrorOutput()`.
    error: bool,
}

impl std::fmt::Debug for SharedOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedOutput")
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

impl SharedOutput {
    /// The output itself.
    pub fn new(output: SharedOutputRef) -> Self {
        Self {
            output,
            error: false,
        }
    }

    /// `$output instanceof ConsoleOutputInterface ? $output->getErrorOutput()
    /// : $output`.
    pub fn error_output_of(output: SharedOutputRef) -> Self {
        let error = output
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .has_error_output();
        Self { output, error }
    }

    /// Runs `f` on the output.
    pub fn with<R>(&self, f: impl FnOnce(&mut dyn OutputInterface) -> R) -> R {
        let mut output = self.output.lock().unwrap_or_else(PoisonError::into_inner);
        if self.error
            && let Some(error_output) = output.get_error_output()
        {
            return f(error_output);
        }
        f(&mut *output)
    }
}
