//! How the messages name a console command: with symfony/console (the
//! `console` feature) as `CommandInvocation::format($command,
//! 'bin/console')`, otherwise by its name, as upstream does when the
//! class does not exist.
//!
//! Upstream: none

/// `class_exists(CommandInvocation::class) ? CommandInvocation::format(
/// $command, 'bin/console') : $command`.
#[cfg(feature = "console")]
pub fn console_command(command: &str) -> String {
    use symfony_console::helper::command_invocation::{Invoked, format};

    format(Invoked::Name(command), Some("bin/console"))
}

/// The name of the command: there is no symfony/console.
#[cfg(not(feature = "console"))]
pub fn console_command(command: &str) -> String {
    command.to_owned()
}
