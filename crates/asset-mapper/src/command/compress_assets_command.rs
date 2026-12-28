//! Port of Symfony\Component\AssetMapper\Command\CompressAssetsCommand.php:
//! `assets:compress`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/CompressAssetsCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Result, console_error, strings};
use crate::compressor::CompressorInterface;

/// `final class CompressAssetsCommand`.
pub struct CompressAssetsCommand {
    compressor: Arc<dyn CompressorInterface>,
}

impl CompressAssetsCommand {
    /// `new CompressAssetsCommand($compressor)`.
    pub fn command(compressor: Arc<dyn CompressorInterface>) -> Result<Command> {
        Command::with_handler(Self { compressor }, None)
    }
}

impl CommandHandler for CompressAssetsCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\CompressAssetsCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "assets:compress",
            Some("Pre-compresses files to serve through a web server"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "paths",
                Some(IS_ARRAY | REQUIRED),
                "The files to compress",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command compresses the given file in Brotli, Zstandard and gzip formats.\n",
                "This is especially useful to serve pre-compressed files through a web server.\n",
                "\n",
                "The existing file will be kept. The compressed files will be created in the same directory.\n",
                "The extension of the compression format will be appended to the original file name.",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let paths = strings(&input.get_argument("paths")?);
        let mut io = SymfonyStyle::new(input, output)?;
        for path in &paths {
            self.compressor.compress(path).map_err(console_error)?;
        }

        io.success(&[&format!(
            "File{} compressed successfully.",
            if paths.len() > 1 { "s" } else { "" }
        )])?;

        Ok(SUCCESS)
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("paths") {
            suggestions.suggest_paths();
        }
        Ok(())
    }
}
