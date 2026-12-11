//! The console commands of `Symfony\Component\Messenger\Command` (feature
//! `console`).
//!
//! Upstream: none

mod stop_workers_command;

pub use stop_workers_command::StopWorkersCommand;
use symfony_console::ConsoleError;

use crate::exception::Throwable;

pub(crate) type Result<T, E = ConsoleError> = std::result::Result<T, E>;

/// A messenger exception, as the console reports it.
#[expect(
    clippy::needless_pass_by_value,
    reason = "used as map_err(console_error)"
)]
pub(crate) fn console_error(error: Throwable) -> ConsoleError {
    ConsoleError::Other {
        class: error.class(),
        message: error.message().to_string_lossy().into_owned(),
    }
}
