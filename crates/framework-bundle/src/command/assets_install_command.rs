//! Port of Symfony\Bundle\FrameworkBundle\Command\AssetsInstallCommand.php:
//! `assets:install`, which copies or links each bundle's public
//! directory (`Resources/public` or `public`) into `<target>/bundles/`.
//!
//! What upstream catches as `\Exception` (a row with the error) is a
//! Filesystem or Finder error here; `\IOException` (the fallback from a
//! symlink to a copy) is a Filesystem I/O error. On Windows upstream
//! shows `OK`, `WARNING` and `ERROR` instead of the marks; the port
//! does too.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/AssetsInstallCommand.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::value::Thrown;
use symfony_console::application::ApplicationHandle;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::CompletionSuggestions;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_argument::{InputArgument, OPTIONAL};
use symfony_console::input::input_option::{Shortcut, VALUE_NONE};
use symfony_console::output::output::{OutputInterface, VERBOSITY_VERBOSE};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_filesystem::{Error as FilesystemError, Filesystem, MirrorOptions};
use symfony_finder::{Finder, fs};

use super::{add_command, argument, text};
use crate::console::application::kernel_of;

/// `AssetsInstallCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\AssetsInstallCommand";

/// `AssetsInstallCommand::METHOD_COPY`.
pub const METHOD_COPY: &str = "copy";
/// `AssetsInstallCommand::METHOD_ABSOLUTE_SYMLINK`.
pub const METHOD_ABSOLUTE_SYMLINK: &str = "absolute symlink";
/// `AssetsInstallCommand::METHOD_RELATIVE_SYMLINK`.
pub const METHOD_RELATIVE_SYMLINK: &str = "relative symlink";

/// `class AssetsInstallCommand extends Command`.
pub struct AssetsInstallCommand {
    filesystem: Filesystem,
    project_dir: String,
    application: Option<ApplicationHandle>,
}

/// What upstream's `try` blocks catch.
#[derive(Debug)]
enum Failure {
    Filesystem(FilesystemError),
    Finder(symfony_finder::Error),
}

impl Failure {
    fn message(&self) -> String {
        match self {
            Self::Filesystem(e) => String::from_utf8_lossy(e.message()).into_owned(),
            Self::Finder(e) => e.to_string(),
        }
    }

    /// `catch (IOException)`.
    fn is_io(&self) -> bool {
        matches!(self, Self::Filesystem(e) if e.is_io())
    }
}

impl From<FilesystemError> for Failure {
    fn from(e: FilesystemError) -> Self {
        Self::Filesystem(e)
    }
}

impl From<symfony_finder::Error> for Failure {
    fn from(e: symfony_finder::Error) -> Self {
        Self::Finder(e)
    }
}

fn thrown(failure: &Failure) -> ConsoleError {
    let class = match failure {
        Failure::Filesystem(e) => e.class().name(),
        Failure::Finder(_) => "Symfony\\Component\\Finder\\Exception\\DirectoryNotFoundException",
    };
    ConsoleError::Thrown(Thrown::new(class, failure.message(), 0))
}

fn bytes(path: &str) -> &[u8] {
    path.as_bytes()
}

impl AssetsInstallCommand {
    /// `new AssetsInstallCommand($filesystem, $projectDir)`.
    ///
    /// # Errors
    ///
    /// What `Command::__construct()` throws.
    pub fn command(filesystem: Filesystem, project_dir: &str) -> Result<Command> {
        Command::with_handler(
            Self {
                filesystem,
                project_dir: project_dir.to_owned(),
                application: None,
            },
            None,
        )
    }

    /// `relativeSymlinkWithFallback()`: a relative link, else an absolute
    /// one, else a copy.
    fn relative_symlink_with_fallback(
        &self,
        origin_dir: &str,
        target_dir: &str,
    ) -> std::result::Result<&'static str, Failure> {
        match self.symlink(origin_dir, target_dir, true) {
            Ok(()) => Ok(METHOD_RELATIVE_SYMLINK),
            Err(e) if e.is_io() => self.absolute_symlink_with_fallback(origin_dir, target_dir),
            Err(e) => Err(e),
        }
    }

    /// `absoluteSymlinkWithFallback()`: an absolute link, else a copy.
    fn absolute_symlink_with_fallback(
        &self,
        origin_dir: &str,
        target_dir: &str,
    ) -> std::result::Result<&'static str, Failure> {
        match self.symlink(origin_dir, target_dir, false) {
            Ok(()) => Ok(METHOD_ABSOLUTE_SYMLINK),
            // fall back to copy
            Err(e) if e.is_io() => self.hard_copy(origin_dir, target_dir),
            Err(e) => Err(e),
        }
    }

    /// `symlink($originDir, $targetDir, $relative)`.
    fn symlink(
        &self,
        origin_dir: &str,
        target_dir: &str,
        relative: bool,
    ) -> std::result::Result<(), Failure> {
        let mut origin_dir = bytes(origin_dir).to_vec();
        if relative {
            let parent = fs::dirname(bytes(target_dir));
            self.filesystem.mkdir(&parent, 0o777)?;
            origin_dir = self
                .filesystem
                .make_path_relative(&origin_dir, &fs::realpath(&parent).unwrap_or_default())?;
        }
        self.filesystem.symlink(&origin_dir, bytes(target_dir))?;
        if !fs::file_exists(bytes(target_dir)) {
            return Err(FilesystemError::io(
                format!("Symbolic link \"{target_dir}\" was created but appears to be broken."),
                Some(bytes(target_dir)),
            )
            .into());
        }
        Ok(())
    }

    /// `hardCopy($originDir, $targetDir)`.
    fn hard_copy(
        &self,
        origin_dir: &str,
        target_dir: &str,
    ) -> std::result::Result<&'static str, Failure> {
        self.filesystem.mkdir(bytes(target_dir), 0o777)?;
        // We use a custom iterator to ignore VCS files
        let mut finder = Finder::create();
        finder.ignore_dot_files(false).r#in(origin_dir)?;
        let mut iterator = finder.get_iterator()?.map(|file| {
            file.map(|f| f.get_pathname().to_vec()).map_err(|e| {
                FilesystemError::new(symfony_filesystem::Class::Runtime, e.to_string())
            })
        });
        self.filesystem.mirror(
            bytes(origin_dir),
            bytes(target_dir),
            Some(&mut iterator),
            MirrorOptions::default(),
        )?;

        Ok(METHOD_COPY)
    }

    /// `getPublicDirectory($container)`: composer.json's
    /// `extra.public-dir`, else `public`.
    fn get_public_directory(&self) -> Result<String> {
        let default_public_dir = "public".to_owned();

        let composer_file_path = format!("{}/composer.json", self.project_dir);

        if !fs::file_exists(bytes(&composer_file_path)) {
            return Ok(default_public_dir);
        }

        let content = self
            .filesystem
            .read_file(bytes(&composer_file_path))
            .map_err(|e| thrown(&e.into()))?;
        let composer_config: serde_json::Value = serde_json::from_slice(&content)
            .map_err(|_| ConsoleError::Thrown(Thrown::new("JsonException", "Syntax error", 4)))?;

        Ok(match &composer_config["extra"]["public-dir"] {
            serde_json::Value::Null => default_public_dir,
            serde_json::Value::String(dir) => dir.clone(),
            other => other.to_string(),
        })
    }

    /// The bundles' rows, whether a copy was made and the exit code.
    fn install(
        &self,
        bundles: &[(String, String)],
        bundles_dir: &str,
        expected_method: &'static str,
        verbose: bool,
    ) -> (Vec<Row>, bool, i64, Vec<String>) {
        let windows = cfg!(windows);
        let mut rows = Vec::new();
        let mut copy_used = false;
        let mut exit_code = 0;
        let mut valid_asset_dirs = Vec::new();
        for (name, path) in bundles {
            let origin_dir = [format!("{path}/Resources/public"), format!("{path}/public")]
                .into_iter()
                .find(|dir| fs::is_dir(bytes(dir)));
            let Some(origin_dir) = origin_dir else {
                continue;
            };

            let lower = name.to_lowercase();
            let asset_dir = lower.strip_suffix("bundle").unwrap_or(&lower).to_owned();
            let target_dir = format!("{bundles_dir}{asset_dir}");
            valid_asset_dirs.push(asset_dir);

            let message = if verbose {
                format!("{name}\n-> {target_dir}")
            } else {
                name.clone()
            };

            let installed = self
                .filesystem
                .remove(&[bytes(&target_dir)])
                .map_err(Failure::from)
                .and_then(|()| match expected_method {
                    METHOD_RELATIVE_SYMLINK => {
                        self.relative_symlink_with_fallback(&origin_dir, &target_dir)
                    }
                    METHOD_ABSOLUTE_SYMLINK => {
                        self.absolute_symlink_with_fallback(&origin_dir, &target_dir)
                    }
                    _ => self.hard_copy(&origin_dir, &target_dir),
                });
            match installed {
                Ok(method) => {
                    if method == METHOD_COPY {
                        copy_used = true;
                    }

                    let mark = if method == expected_method {
                        format!(
                            "<fg=green;options=bold>{}</>",
                            if windows { "OK" } else { "\u{2714}" }
                        )
                    } else {
                        format!(
                            "<fg=yellow;options=bold>{}</>",
                            if windows { "WARNING" } else { "!" }
                        )
                    };
                    rows.push(Row::cells([mark, message, method.to_owned()]));
                }
                Err(e) => {
                    exit_code = 1;
                    let mark = format!(
                        "<fg=red;options=bold>{}</>",
                        if windows { "ERROR" } else { "\u{2718}" }
                    );
                    rows.push(Row::cells([mark, message, e.message()]));
                }
            }
        }
        (rows, copy_used, exit_code, valid_asset_dirs)
    }

    /// Removes the assets of the bundles that no longer exist.
    fn clean_up(&self, bundles_dir: &str, valid_asset_dirs: Vec<String>) -> Result<()> {
        let mut finder = Finder::create();
        finder
            .depth(0)
            .and_then(|f| f.directories().exclude(valid_asset_dirs).r#in(bundles_dir))
            .map_err(|e| thrown(&e.into()))?;
        let dirs_to_remove = finder
            .get_iterator()
            .map_err(|e| thrown(&e.into()))?
            .map(|file| file.map(|f| f.get_pathname().to_vec()))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| thrown(&e.into()))?;
        let dirs: Vec<&[u8]> = dirs_to_remove.iter().map(Vec::as_slice).collect();
        self.filesystem.remove(&dirs).map_err(|e| thrown(&e.into()))
    }
}

impl CommandHandler for AssetsInstallCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "assets:install",
            Some("Install bundle's web assets under a public directory"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputArgument::new(
                "target",
                Some(OPTIONAL),
                "The target directory",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        for (name, description) in [
            ("symlink", "Symlink the assets instead of copying them"),
            ("relative", "Make relative symlinks"),
            (
                "no-cleanup",
                "Do not remove the assets of the bundles that no longer exist",
            ),
        ] {
            command.add_option(
                name,
                Shortcut::None,
                Some(VALUE_NONE),
                description,
                Value::Null,
                SuggestedValues::None,
            )?;
        }
        command.set_help(include_str!("assets_install_command_help.txt"));
        Ok(())
    }

    fn complete(
        &mut self,
        _command: &mut Command,
        input: &CompletionInput,
        suggestions: &mut CompletionSuggestions,
    ) -> Result<()> {
        if input.must_suggest_argument_values_for("target") {
            suggestions.suggest_directories();
        }
        Ok(())
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.application = application.cloned();
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let application = self
            .application
            .as_ref()
            .map(ApplicationHandle::application);
        let Some(kernel) = application.as_ref().and_then(kernel_of) else {
            return Err(ConsoleError::Thrown(Thrown::new(
                "Error",
                "Call to undefined method Symfony\\Component\\Console\\Application::getKernel()",
                0,
            )));
        };
        let target = input.get_argument("target")?;
        let mut target_arg = target
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().trim_end_matches('/').to_owned());
        if target_arg.is_empty() || target_arg == "0" {
            target_arg = self.get_public_directory()?;
        }

        if !fs::is_dir(bytes(&target_arg)) {
            target_arg = format!("{}/{target_arg}", kernel.get_project_dir());

            if !fs::is_dir(bytes(&target_arg)) {
                return Err(ConsoleError::InvalidArgument(format!(
                    "The target directory \"{target_arg}\" does not exist."
                )));
            }
        }

        let bundles_dir = format!("{target_arg}/bundles/");

        let relative = input.get_option("relative")?.is_truthy();
        let symlink = input.get_option("symlink")?.is_truthy();
        let no_cleanup = input.get_option("no-cleanup")?.is_truthy();
        let verbose = VERBOSITY_VERBOSE <= output.get_verbosity();

        let mut io = SymfonyStyle::new(input, output)?;
        io.new_line(1)?;

        let expected_method = if relative {
            io.text(&["Trying to install assets as <info>relative symbolic links</info>."])?;
            METHOD_RELATIVE_SYMLINK
        } else if symlink {
            io.text(&["Trying to install assets as <info>absolute symbolic links</info>."])?;
            METHOD_ABSOLUTE_SYMLINK
        } else {
            io.text(&["Installing assets as <info>hard copies</info>."])?;
            METHOD_COPY
        };

        io.new_line(1)?;

        let bundles: Vec<(String, String)> = kernel
            .get_bundles()
            .into_iter()
            .map(|(_, bundle)| (bundle.get_name(), bundle.get_path()))
            .collect();
        let (rows, copy_used, exit_code, valid_asset_dirs) =
            self.install(&bundles, &bundles_dir, expected_method, verbose);

        // remove the assets of the bundles that no longer exist
        if !no_cleanup && fs::is_dir(bytes(&bundles_dir)) {
            self.clean_up(&bundles_dir, valid_asset_dirs)?;
        }

        let has_rows = !rows.is_empty();
        if has_rows {
            io.table(
                vec![
                    Cell::from(""),
                    Cell::from("Bundle"),
                    Cell::from("Method / Error"),
                ],
                rows,
            )?;
        }

        if exit_code == 0 {
            if copy_used {
                io.note(&["Some assets were installed via copy. If you make changes to these assets you have to run this command again."])?;
            }
            io.success(&[if has_rows {
                "All assets were successfully installed."
            } else {
                "No assets were provided by any bundle."
            }])?;
        } else {
            io.error(&["Some errors occurred while installing assets."])?;
        }

        Ok(exit_code)
    }
}

/// `new AssetsInstallCommand($filesystem, $projectDir)` for a container's
/// class registry (a `Filesystem` has no state).
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add_command(registry, CLASS, |arguments| {
        AssetsInstallCommand::command(
            Filesystem::new(),
            &text(&argument(arguments, 1, "projectDir").unwrap_or_default()),
        )
    });
}
