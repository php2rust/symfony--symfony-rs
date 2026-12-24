//! Port of Symfony\Component\VarDumper\Command\ServerDumpCommand.php.
//!
//! A descriptor's error ends `listen()` and is the command's error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Command/ServerDumpCommand.php

use std::ops::ControlFlow;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::Value;
use symfony_var_dumper::server::dump_server::DumpServer;
use symfony_var_dumper::{CliDumper, HtmlDumper};

use super::cli_descriptor::CliDescriptor;
use super::dump_descriptor_interface::DumpDescriptorInterface;
use super::html_descriptor::HtmlDescriptor;
use crate::attribute::as_command::AsCommand;
use crate::command::command::{Command, CommandHandler};
use crate::completion::completion_input::CompletionInput;
use crate::completion::suggestion::CompletionSuggestions;
use crate::exception::{ConsoleError, Result};
use crate::input::SuggestedValues;
use crate::input::input::Input;
use crate::input::input_option::{Shortcut, VALUE_REQUIRED};
use crate::output::output::OutputInterface;
use crate::style::symfony_style::SymfonyStyle;

/// The class name.
pub const CLASS: &str = "Symfony\\Component\\VarDumper\\Command\\ServerDumpCommand";

/// `ServerDumpCommand` (`server:dump`).
pub struct ServerDumpCommand {
    server: DumpServer,
    descriptors: Vec<(String, Box<dyn DumpDescriptorInterface>)>,
}

impl std::fmt::Debug for ServerDumpCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerDumpCommand")
            .field("server", &self.server)
            .field("formats", &self.get_available_formats())
            .finish_non_exhaustive()
    }
}

impl ServerDumpCommand {
    /// `new ServerDumpCommand($server, $descriptors)`: the given
    /// descriptors by format, then `cli` and `html` where not given.
    ///
    /// # Errors
    ///
    /// What configuring the command threw.
    pub fn command(
        server: DumpServer,
        descriptors: Vec<(String, Box<dyn DumpDescriptorInterface>)>,
    ) -> Result<Command> {
        let mut all = descriptors;
        let defaults: [(&str, Box<dyn DumpDescriptorInterface>); 2] = [
            ("cli", Box::new(CliDescriptor::new(CliDumper::default()))),
            (
                "html",
                Box::new(HtmlDescriptor::new(Box::new(HtmlDumper::default()))),
            ),
        ];
        for (format, descriptor) in defaults {
            if !all.iter().any(|(f, _)| f == format) {
                all.push((format.to_owned(), descriptor));
            }
        }
        Command::with_handler(
            Self {
                server,
                descriptors: all,
            },
            None,
        )
    }

    fn get_available_formats(&self) -> Vec<String> {
        self.descriptors.iter().map(|(f, _)| f.clone()).collect()
    }
}

impl CommandHandler for ServerDumpCommand {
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
        command.add_option(
            "format",
            Shortcut::None,
            Some(VALUE_REQUIRED),
            &format!(
                "The output format ({})",
                self.get_available_formats().join(", ")
            ),
            Value::from("cli"),
            SuggestedValues::None,
        )?;
        command.set_help(concat!(
            "<info>%command.name%</info> starts a dump server that collects and displays\n",
            "dumps in a single place for debugging you application:\n",
            "\n",
            "  <info>php %command.full_name%</info>\n",
            "\n",
            "You can consult dumped data in HTML format in your browser by providing the <info>--format=html</info> option\n",
            "and redirecting the output to a file:\n",
            "\n",
            "  <info>php %command.full_name% --format=\"html\" > dump.html</info>\n",
        ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let format = php_value::ops::to_string(&input.get_option("format")?)
            .map_err(ConsoleError::Thrown)?;
        let format = String::from_utf8_lossy(format.as_bytes()).into_owned();
        let Some(index) = self.descriptors.iter().position(|(f, _)| *f == format) else {
            return Err(ConsoleError::InvalidArgument(format!(
                "Unsupported format \"{format}\"."
            )));
        };

        let mut styles = SymfonyStyle::with_error_style(input, output)?;
        styles.error_io().title("Symfony Var Dumper Server")?;

        self.server.start().map_err(ConsoleError::Thrown)?;

        let host = self.server.get_host().to_owned();
        styles
            .error_io()
            .success(&[&format!("Server listening on {host}")])?;
        styles
            .error_io()
            .comment(&["Quit the server with CONTROL-C."])?;

        let descriptor = &mut self.descriptors[index].1;
        let io = styles.io();
        let mut failure = None;
        self.server
            .listen(|data, context, client_id| {
                match descriptor.describe(io, &data, &context, client_id) {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(e) => {
                        failure = Some(e);
                        ControlFlow::Break(())
                    }
                }
            })
            .map_err(ConsoleError::Thrown)?;
        failure.map_or(Ok(0), Err)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_option_values_for("format") {
            let values: Vec<Value> = self
                .get_available_formats()
                .iter()
                .map(|f| Value::from(f.as_str()))
                .collect();
            suggestions.suggest_values(&values);
        }
        Ok(())
    }
}
