//! Port of Symfony\Component\AssetMapper\Command\ImportMapRequireCommand.php:
//! `importmap:require`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/ImportMapRequireCommand.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, FAILURE, SUCCESS};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{IS_ARRAY, REQUIRED};
use symfony_console::input::input_option::{Shortcut, VALUE_NONE, VALUE_REQUIRED};
use symfony_console::output::output::{OUTPUT_NORMAL, OutputInterface};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_filesystem::Path;

use super::version_problem_command_trait::render_version_problems;
use super::{Result, console_error, strings, text};
use crate::import_map::{
    ImportMapEntries, ImportMapEntry, ImportMapManager, ImportMapPackageManager,
    PackageRequireOptions, VersionChecker,
};

/// `final class ImportMapRequireCommand`.
pub struct ImportMapRequireCommand {
    import_map_manager: Arc<dyn ImportMapPackageManager>,
    import_map_version_checker: Arc<dyn VersionChecker>,
    project_dir: Vec<u8>,
}

impl ImportMapRequireCommand {
    /// `new ImportMapRequireCommand($importMapManager,
    /// $importMapVersionChecker, $projectDir)`.
    pub fn command(
        import_map_manager: Arc<dyn ImportMapPackageManager>,
        import_map_version_checker: Arc<dyn VersionChecker>,
        project_dir: &[u8],
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                import_map_manager,
                import_map_version_checker,
                project_dir: project_dir.to_vec(),
            },
            None,
        )
    }
}

impl ImportMapRequireCommand {
    /// The verbose table of the new packages: their path relative to the
    /// project directory.
    fn render_table(
        &self,
        io: &mut SymfonyStyle<'_>,
        new_packages: &[ImportMapEntry],
    ) -> Result<()> {
        let mut rows = Vec::new();
        for package in new_packages {
            let relative = Path::make_relative(&package.path, &self.project_dir)
                .map_err(|e| console_error(e.into()))?;
            rows.push(Row::cells([
                text(&package.import_name),
                package
                    .version
                    .as_deref()
                    .map_or_else(|| "-".to_owned(), text),
                text(&relative),
            ]));
        }
        io.table(
            vec![
                Cell::from("Package"),
                Cell::from("Version"),
                Cell::from("Path"),
            ],
            rows,
        )
    }
}

impl CommandHandler for ImportMapRequireCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\ImportMapRequireCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "importmap:require",
            Some("Require JavaScript packages"),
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
                "The packages to add",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "entrypoint",
                Shortcut::None,
                Some(VALUE_NONE),
                "Make the packages an entrypoint?",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "path",
                Shortcut::None,
                Some(VALUE_REQUIRED),
                "The local path where the package lives relative to the project root",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "no-esm",
                Shortcut::None,
                Some(VALUE_NONE),
                "Download raw package files instead of using jsDelivr's ESM resolver?",
                Value::Null,
                SuggestedValues::None,
            )?
            .add_option(
                "dry-run",
                Shortcut::None,
                Some(VALUE_NONE),
                "Simulate the installation of the packages",
                Value::Null,
                SuggestedValues::None,
            )?
            .set_help(concat!(
                "The <info>%command.name%</info> command adds packages to <comment>importmap.php</comment> usually\n",
                "by finding a CDN URL for the given package and version.\n",
                "\n",
                "For example:\n",
                "\n",
                "    <info>%command.invocation% lodash</info>\n",
                "    <info>%command.invocation% \"lodash@^4.15\"</info>\n",
                "\n",
                "You can also require specific paths of a package:\n",
                "\n",
                "    <info>%command.invocation% \"chart.js/auto\"</info>\n",
                "\n",
                "Or require one package/file, but alias its name in your import map:\n",
                "\n",
                "    <info>%command.invocation% \"vue/dist/vue.esm-bundler.js=vue\"</info>\n",
                "\n",
                "Sometimes, a package may require other packages and multiple new items may be added\n",
                "to the import map.\n",
                "\n",
                "You can also require multiple packages at once:\n",
                "\n",
                "    <info>%command.invocation% \"lodash@^4.15\" \"@hotwired/stimulus\"</info>\n",
                "\n",
                "To add an importmap entry pointing to a local file, use the <info>path</info> option:\n",
                "\n",
                "    <info>%command.invocation% \"any_module_name\" --path=./assets/some_file.js</info>\n",
                "\n",
                "Remote packages are downloaded as the ESM build jsDelivr generates for them. When that build\n",
                "is broken for a package, use the <info>--no-esm</info> option to download the files the package\n",
                "publishes instead. The path to the file is then required:\n",
                "\n",
                "    <info>%command.invocation% \"fullcalendar/index.global.js=fullcalendar\" --no-esm</info>\n",
                "\n",
                "To simulate the installation, use the <info>--dry-run</info> option:\n",
                "\n",
                "    <info>%command.invocation% \"any_module_name\" --dry-run -v</info>\n",
                "\n",
                "When this option is enabled, this command does not perform any write operations to the filesystem.\n",
            ));
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let package_list = strings(&input.get_argument("packages")?);
        let path_option = input.get_option("path")?;
        let no_esm = input.get_option("no-esm")?.is_truthy();
        let dry_run = input.get_option("dry-run")?.is_truthy();
        let entrypoint = input.get_option("entrypoint")?.is_truthy();
        let mut io = SymfonyStyle::new(input, output)?;

        let path = if path_option.is_truthy() {
            if package_list.len() > 1 {
                io.error(&[
                    "The \"--path\" option can only be used when you require a single package.",
                ])?;

                return Ok(FAILURE);
            }

            if no_esm {
                io.error(&[
                    "The \"--no-esm\" option cannot be used with \"--path\": a local package is never downloaded from jsDelivr.",
                ])?;

                return Ok(FAILURE);
            }

            Some(
                path_option
                    .to_php_string()
                    .map_or_default(|text| text.as_bytes().to_vec()),
            )
        } else {
            None
        };

        if dry_run {
            io.writeln_all(
                &[
                    "",
                    "<comment>[DRY-RUN]</comment> No changes will apply to the importmap configuration.",
                    "",
                ],
                OUTPUT_NORMAL,
            )?;
        }

        let mut packages = Vec::new();
        for package_name in &package_list {
            let Some(parts) =
                ImportMapManager::parse_package_name(package_name).map_err(console_error)?
            else {
                io.error(&[&format!(
                    "Package \"{}\" is not a valid package name format. Use the format PACKAGE@VERSION - e.g. \"lodash\" or \"lodash@^4\"",
                    text(package_name)
                )])?;

                return Ok(FAILURE);
            };

            packages.push(
                PackageRequireOptions::new(
                    parts.package,
                    parts.version.as_deref(),
                    parts.alias.as_deref(),
                    path.as_deref(),
                    entrypoint,
                )
                .with_use_esm(!no_esm),
            );
        }

        let new_packages = if dry_run {
            self.import_map_manager
                .require_packages(packages, &mut ImportMapEntries::new([]))
        } else {
            self.import_map_manager.require(packages)
        }
        .map_err(console_error)?;

        render_version_problems(&*self.import_map_version_checker, io.output())?;

        let new_package_names: Vec<String> = new_packages
            .iter()
            .map(|package| text(&package.import_name))
            .collect();

        let mut messages = vec![if let [name] = new_package_names.as_slice() {
            format!("Package \"{name}\" added to importmap.php.")
        } else {
            format!(
                "{} new items ({}) added to the importmap.php!",
                new_packages.len(),
                new_package_names.join(", ")
            )
        }];

        if io.is_verbose() {
            self.render_table(&mut io, &new_packages)?;
        }

        if let [package] = new_packages.as_slice() {
            messages.push(format!(
                "Use the new package normally by importing \"{}\".",
                text(&package.import_name)
            ));
        }

        let messages: Vec<&str> = messages.iter().map(String::as_str).collect();
        io.success(&messages)?;

        if dry_run {
            io.writeln_all(
                &[
                    "<comment>[DRY-RUN]</comment> No changes applied to the importmap configuration.",
                    "",
                ],
                OUTPUT_NORMAL,
            )?;
        }

        Ok(SUCCESS)
    }
}
