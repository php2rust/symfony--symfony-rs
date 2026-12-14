//! `Symfony\Component\Console\Messenger` and console's
//! `RunCommandFailedException`: running a console command from a message.
//!
//! symfony/messenger depends on symfony/console (its commands), so these
//! console classes live here, behind the `console` feature, as
//! symfony-uid's `UidValueResolver` does.
//!
//! Upstream: none

pub mod run_command_context;
pub mod run_command_failed_exception;
pub mod run_command_message;
pub mod run_command_message_handler;

pub use run_command_context::RunCommandContext;
pub use run_command_failed_exception::{FailedWith, RunCommandFailedException};
pub use run_command_message::RunCommandMessage;
pub use run_command_message_handler::RunCommandMessageHandler;
