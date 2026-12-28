//! Port of Symfony\Component\AssetMapper\Command\ImportMapRemoveCommand.php:
//! `importmap:remove`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/ImportMapRemoveCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, REQUIRED};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::{Result, console_error, strings, text};
use crate::import_map::ImportMapManager;

/// `final class ImportMapRemoveCommand`.
pub struct ImportMapRemoveCommand {
    import_map_manager: Arc<ImportMapManager>,
}

impl ImportMapRemoveCommand {
    /// `new ImportMapRemoveCommand($importMapManager)`.
    pub fn command(import_map_manager: Arc<ImportMapManager>) -> Result<Command> {
        Command::with_handler(Self { import_map_manager }, None)
    }
}

impl CommandHandler for ImportMapRemoveCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\ImportMapRemoveCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "importmap:remove",
            Some("Remove JavaScript packages"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command
            .add_argument(
                "packages",
                Some(IS_ARRAY | REQUIRED),
                "The packages to remove",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command removes packages from the <comment>importmap.php</comment>.\n",
                "If a package was downloaded into your app, the downloaded file will also be removed.\n",
                "\n",
                "For example:\n",
                "\n",
                "    <info>%command.invocation% lodash</info>",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let package_list = strings(&input.get_argument("packages")?);
        let mut io = SymfonyStyle::new(input, output)?;
        let packages: Vec<&[u8]> = package_list.iter().map(Vec::as_slice).collect();
        self.import_map_manager
            .remove(&packages)
            .map_err(console_error)?;

        if let [package] = package_list.as_slice() {
            io.success(&[&format!(
                "Removed \"{}\" from importmap.php.",
                text(package)
            )])?;
        } else {
            io.success(&[&format!(
                "Removed {} items from importmap.php.",
                package_list.len()
            )])?;
        }

        Ok(SUCCESS)
    }
}
