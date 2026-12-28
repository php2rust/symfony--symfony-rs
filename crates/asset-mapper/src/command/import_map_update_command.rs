//! Port of Symfony\Component\AssetMapper\Command\ImportMapUpdateCommand.php:
//! `importmap:update`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/ImportMapUpdateCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, OPTIONAL};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;

use super::version_problem_command_trait::render_version_problems;
use super::{Result, console_error, strings, text};
use crate::import_map::{ImportMapPackageManager, VersionChecker};

/// `final class ImportMapUpdateCommand`.
pub struct ImportMapUpdateCommand {
    import_map_manager: Arc<dyn ImportMapPackageManager>,
    import_map_version_checker: Arc<dyn VersionChecker>,
}

impl ImportMapUpdateCommand {
    /// `new ImportMapUpdateCommand($importMapManager,
    /// $importMapVersionChecker)`.
    pub fn command(
        import_map_manager: Arc<dyn ImportMapPackageManager>,
        import_map_version_checker: Arc<dyn VersionChecker>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                import_map_manager,
                import_map_version_checker,
            },
            None,
        )
    }
}

impl CommandHandler for ImportMapUpdateCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\ImportMapUpdateCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "importmap:update",
            Some("Update JavaScript packages to their latest versions"),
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
                Some(IS_ARRAY | OPTIONAL),
                "List of packages' names",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command will update all from the 3rd part packages\n",
                "in <comment>importmap.php</comment> to their latest version, including downloaded packages.\n",
                "\n",
                "   <info>%command.invocation%</info>\n",
                "\n",
                "Or specific packages only:\n",
                "\n",
                "    <info>%command.invocation% <packages></info>",
            ));
        Ok(())
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let packages = strings(&input.get_argument("packages")?);

        let mut io = SymfonyStyle::new(input, output)?;
        let names: Vec<&[u8]> = packages.iter().map(Vec::as_slice).collect();
        let updated_packages = self
            .import_map_manager
            .update(&names)
            .map_err(console_error)?;

        render_version_problems(&*self.import_map_version_checker, io.output())?;

        if packages.is_empty() {
            io.success(&["Updated all packages in importmap.php."])?;
        } else {
            let names: Vec<String> = updated_packages
                .iter()
                .map(|entry| text(&entry.import_name))
                .collect();
            io.success(&[&format!(
                "Updated {} package{} in importmap.php.",
                names.join(", "),
                if updated_packages.len() > 1 { "s" } else { "" },
            )])?;
        }

        Ok(SUCCESS)
    }
}
