//! Port of Symfony\Component\AssetMapper\Command\ImportMapInstallCommand.php:
//! `importmap:install`.
//!
//! The progress bar writes to a buffer that reaches the output (the error
//! output of a console output, as PHP's `ProgressBar` picks it) once the
//! downloads end; nothing else writes in between, so the output is the
//! same.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Command/ImportMapInstallCommand.php

use std::sync::{Arc, Mutex, PoisonError};

use symfony_console::ConsoleError;
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler, SUCCESS};
use symfony_console::helper::progress_bar::ProgressBar;
use symfony_console::input::input::Input;
use symfony_console::output::output::{OUTPUT_RAW, Output, OutputInterface, Sink};
use symfony_console::output::shared_output::{SharedOutput, SharedOutputRef};
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_http_client::contracts::ResponseInterface;

use super::{Result, console_error, str_replace, text};
use crate::import_map::PackageDownloader;

/// The bytes the progress bar wrote.
#[derive(Debug, Default)]
struct Pending(Vec<u8>);

impl Sink for Pending {
    fn do_write(&mut self, message: &str, newline: bool) {
        self.0.extend_from_slice(message.as_bytes());
        if newline {
            self.0.push(b'\n');
        }
    }
}

/// `final class ImportMapInstallCommand`.
pub struct ImportMapInstallCommand {
    package_downloader: Arc<dyn PackageDownloader>,
    project_dir: Vec<u8>,
}

impl ImportMapInstallCommand {
    /// `new ImportMapInstallCommand($packageDownloader, $projectDir)`.
    pub fn command(
        package_downloader: Arc<dyn PackageDownloader>,
        project_dir: impl Into<Vec<u8>>,
    ) -> Result<Command> {
        Command::with_handler(
            Self {
                package_downloader,
                project_dir: project_dir.into(),
            },
            None,
        )
    }
}

/// `$output instanceof ConsoleOutputInterface ? $output->getErrorOutput() : $output`.
fn progress_target(output: &mut dyn OutputInterface) -> Result<&mut dyn OutputInterface> {
    if output.has_error_output() {
        return output
            .get_error_output()
            .ok_or_else(|| ConsoleError::Runtime("The error output went away.".to_owned()));
    }
    Ok(output)
}

impl CommandHandler for ImportMapInstallCommand {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\AssetMapper\\Command\\ImportMapInstallCommand"
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "importmap:install",
            Some("Download all assets that should be downloaded"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let buffer = {
            let target = progress_target(output)?;
            let formatter = target.get_formatter().clone();
            Arc::new(Mutex::new(Output::with_sink(
                Pending::default(),
                Some(target.get_verbosity()),
                target.is_decorated(),
                Some(formatter),
            )))
        };
        let shared: SharedOutputRef = buffer.clone();

        let progress_bar = Mutex::new(ProgressBar::new(
            SharedOutput::new(shared),
            0,
            ProgressBar::DEFAULT_MIN_SECONDS_BETWEEN_REDRAWS,
        ));
        progress_bar
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .set_format("<info>%current%/%max%</info> %bar% %url%");
        let failure: Mutex<Option<ConsoleError>> = Mutex::new(None);
        let on_progress = |_package: &[u8],
                           event: &str,
                           response: &dyn ResponseInterface,
                           total_packages: usize| {
            let mut bar = progress_bar.lock().unwrap_or_else(PoisonError::into_inner);
            let url = response
                .get_info(Some("url"))
                .to_php_string()
                .unwrap_or_default();
            bar.set_message(&url.to_string_lossy(), "url");
            let mut step = || -> Result<()> {
                if 0 == bar.get_max_steps() {
                    bar.set_max_steps(Some(i64::try_from(total_packages).unwrap_or(i64::MAX)));
                    bar.start(None, 0)?;
                }

                if "finished" == event {
                    bar.advance(1)?;
                }
                Ok(())
            };
            if let Err(e) = step() {
                failure
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get_or_insert(e);
            }
        };
        let downloaded_packages = self
            .package_downloader
            .download_packages(Some(&on_progress))
            .map_err(console_error)?;
        if let Some(e) = failure.into_inner().unwrap_or_else(PoisonError::into_inner) {
            return Err(e);
        }
        let mut progress_bar = progress_bar
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        progress_bar.finish()?;
        progress_bar.clear()?;

        let written = std::mem::take(
            &mut buffer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .sink_mut()
                .0,
        );
        if !written.is_empty() {
            progress_target(output)?.write_messages(
                &[&String::from_utf8_lossy(&written)],
                false,
                OUTPUT_RAW,
            )?;
        }

        let mut io = SymfonyStyle::new(input, output)?;
        if downloaded_packages.is_empty() {
            io.success(&["No assets to install."])?;

            return Ok(SUCCESS);
        }

        let project_dir = [self.project_dir.as_slice(), b"/"].concat();
        io.success(&[&format!(
            "Downloaded {} package{} into {}.",
            downloaded_packages.len(),
            if 1 == downloaded_packages.len() {
                ""
            } else {
                "s"
            },
            text(&str_replace(
                &project_dir,
                b"",
                &self.package_downloader.get_vendor_dir()
            )),
        )])?;

        Ok(SUCCESS)
    }
}
