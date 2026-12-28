//! The console commands of `Symfony\Component\Messenger\Command` (feature
//! `console`).
//!
//! Upstream: none

mod abstract_failed_messages_command;
mod consume_messages_command;
mod debug_command;
mod failed_messages_remove_command;
mod failed_messages_retry_command;
mod failed_messages_show_command;
mod setup_transports_command;
mod show_messages_command;
mod stats_command;
mod stop_workers_command;

pub use abstract_failed_messages_command::FailureTransports;
pub use consume_messages_command::{ConsumeMessagesCommand, ConsumeOptions};
pub use debug_command::{
    BusEntry, BusMapping, DebugCommand, DebugRouting, HandlerMapping, MiddlewareClass,
};
pub use failed_messages_remove_command::FailedMessagesRemoveCommand;
pub use failed_messages_retry_command::{
    FailedMessagesRetryCommand, RetryOptions, SIGALRM, SIGINT, SIGQUIT, SIGTERM,
};
pub use failed_messages_show_command::FailedMessagesShowCommand;
use php2rs_compatibility_tools::value::Thrown;
pub use setup_transports_command::{InboxLocator, SetupTransportsCommand};
pub use show_messages_command::ShowMessagesCommand;
pub use stats_command::StatsCommand;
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

/// A messenger exception as a PHP exception object, with its previous
/// ones.
pub(crate) fn thrown(error: &Throwable) -> Thrown {
    crate::exception::to_thrown(error)
}

/// `$container->get($id)` of a service the container does not hold.
pub(crate) fn not_found(id: &str) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
        format!("You have requested a non-existent service \"{id}\"."),
        0,
    ))
}
