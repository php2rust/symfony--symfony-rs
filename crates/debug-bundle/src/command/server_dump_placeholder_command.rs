//! Port of Symfony\Bundle\DebugBundle\Command\ServerDumpPlaceholderCommand.php:
//! a `server:dump` command that has the definition, help and description of
//! the var-dumper's `ServerDumpCommand`, but only tells how to turn the dump
//! server on.
//!
//! PHP makes the replaced command's `DumpServer` without its constructor.
//! Here it is a `DumpServer` on an empty host: making one opens no socket.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/debug-bundle Command/ServerDumpPlaceholderCommand.php

use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::Result;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_console::var_dumper::dump_descriptor_interface::DumpDescriptorInterface;
use symfony_console::var_dumper::server_dump_command::ServerDumpCommand;
use symfony_var_dumper::server::dump_server::DumpServer;

/// `ServerDumpPlaceholderCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\DebugBundle\\Command\\ServerDumpPlaceholderCommand";

/// The warning `execute()` writes.
const WARNING: &str = "In order to use the VarDumper server, set the \"debug.dump_destination\" config option to \"tcp://%env(VAR_DUMPER_SERVER)%\"";

/// `class ServerDumpPlaceholderCommand extends Command`.
pub struct ServerDumpPlaceholderCommand {
    replaced_command: Command,
}

impl std::fmt::Debug for ServerDumpPlaceholderCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerDumpPlaceholderCommand")
            .finish_non_exhaustive()
    }
}

impl ServerDumpPlaceholderCommand {
    /// `new ServerDumpPlaceholderCommand($server, $descriptors)` as a
    /// console command. The server is not used, as in PHP.
    ///
    /// # Errors
    ///
    /// What configuring the replaced command or this command throws.
    pub fn command(
        _server: Option<DumpServer>,
        descriptors: Vec<(String, Box<dyn DumpDescriptorInterface>)>,
    ) -> Result<Command> {
        let replaced_command = ServerDumpCommand::command(DumpServer::new("", None), descriptors)?;
        Command::with_handler(Self { replaced_command }, None)
    }
}

impl CommandHandler for ServerDumpPlaceholderCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "server:dump",
            Some("Start a dump server that collects and displays dumps in a single place"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition(self.replaced_command.get_definition().clone());
        command.set_help(self.replaced_command.get_help());
        command.set_description(self.replaced_command.get_description());
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        SymfonyStyle::new(input, output)?
            .get_error_style()?
            .warning(&[WARNING])?;
        Ok(8)
    }
}
