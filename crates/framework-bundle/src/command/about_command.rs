//! Port of Symfony\Bundle\FrameworkBundle\Command\AboutCommand.php:
//! `about`, which shows information about the project.
//!
//! The PHP section describes the PHP this port reproduces: version
//! [`PHP_VERSION`] (PLAN.md's pinned PHP), 64 bits, without the intl,
//! `OPcache`, `APCu` and `Xdebug` extensions (`Intl locale` is `n/a`, the
//! others `Not installed`). The kernel's class is the class of the
//! container's `kernel` service. `diff()` of the dates refuses a default
//! time zone that is not UTC or a fixed offset (php-date), and the command
//! fails with that refusal there.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/AboutCommand.php

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::value::Thrown;
use symfony_clock::php::{DateTimeImmutable, date_default_timezone_get};
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::helper::helper::Helper;
use symfony_console::helper::table::Row;
use symfony_console::helper::table_cell::Cell;
use symfony_console::input::input::Input;
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_http_kernel::kernel::{END_OF_LIFE, END_OF_MAINTENANCE, MINOR_VERSION};

use super::{application_kernel, constructor_error, di_error};

/// `AboutCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\AboutCommand";

/// `PHP_VERSION`: the PHP version the port reproduces.
pub const PHP_VERSION: &str = "8.4.27";

/// `#[AsCommand(name: 'about', description: ...)] class AboutCommand
/// extends Command`.
#[derive(Default)]
pub struct AboutCommand {
    application: Arc<Mutex<Option<ApplicationHandle>>>,
}

impl AboutCommand {
    /// `new AboutCommand()`.
    pub fn command() -> Result<Command> {
        Command::with_handler(Self::default(), None)
    }
}

impl CommandHandler for AboutCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "about",
            Some("Display information about the current project"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_help(concat!(
            "The <info>%command.name%</info> command displays information about the current Symfony project.\n",
            "\n",
            "The <info>PHP</info> section displays important configuration that could affect your application. The values might\n",
            "be different between web and CLI.",
        ));
        Ok(())
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        *self
            .application
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = application.cloned();
    }

    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let application = self
            .application
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let kernel = application_kernel(application.as_ref())?;

        let build_dir = kernel.get_build_dir();
        let share_dir = kernel.get_share_dir();
        let project_dir = kernel.get_project_dir();
        let cache_dir = kernel.get_cache_dir();
        let log_dir = kernel.get_log_dir().unwrap_or_default();
        let kernel_class = match kernel
            .get_container()
            .map_err(|e| di_error(&e))?
            .get("kernel", InvalidBehavior::Exception)
            .map_err(|e| di_error(&e))?
        {
            Some(Value::Object(object)) => object.class().to_owned(),
            other => other.unwrap_or_default().value_name(),
        };

        let version = match symfony_config::composer::get_pretty_version("symfony/http-kernel")
            .map_err(|e| composer_error(&e))?
        {
            Some(version) => version,
            None => symfony_config::composer::get_pretty_version("symfony/symfony")
                .map_err(|e| composer_error(&e))?
                .unwrap_or_default(),
        };
        let now = DateTimeImmutable::now();

        let row = |label: &str, value: String| Row::cells([Cell::from(label), Cell::from(value)]);
        let title = |title: &str| Row::cells([Cell::from(title)]);
        let size = |path: &str| -> Result<String> {
            Ok(format!(
                "{} (<comment>{}</>)",
                format_path(path, &project_dir),
                format_file_size(path)
            ))
        };

        let rows = vec![
            title("<info>Symfony</>"),
            Row::separator(),
            row("Version", version),
            row(
                "Long-Term Support",
                if MINOR_VERSION == 4 { "Yes" } else { "No" }.to_owned(),
            ),
            row(
                "End of maintenance",
                format!(
                    "{END_OF_MAINTENANCE}{}",
                    expiration(&now, END_OF_MAINTENANCE)?
                ),
            ),
            row(
                "End of life",
                format!("{END_OF_LIFE}{}", expiration(&now, END_OF_LIFE)?),
            ),
            Row::separator(),
            title("<info>Kernel</>"),
            Row::separator(),
            row("Type", kernel_class),
            row("Environment", kernel.get_environment()),
            row(
                "Debug",
                if kernel.is_debug() { "true" } else { "false" }.to_owned(),
            ),
            row("Charset", kernel.get_charset()),
            row("Cache directory", size(&cache_dir)?),
            row("Build directory", size(&build_dir)?),
            row(
                "Share directory",
                match &share_dir {
                    None => "none".to_owned(),
                    Some(share_dir) => size(share_dir)?,
                },
            ),
            row("Log directory", size(&log_dir)?),
            Row::separator(),
            title("<info>PHP</>"),
            Row::separator(),
            row("Version", PHP_VERSION.to_owned()),
            row("Architecture", "64 bits".to_owned()),
            row("Intl locale", "n/a".to_owned()),
            row(
                "Timezone",
                format!(
                    "{} (<comment>{}</>)",
                    date_default_timezone_get().get_name(),
                    now.format("Y-m-d\\TH:i:sP")
                ),
            ),
            row("OPcache", "Not installed".to_owned()),
            row("APCu", "Not installed".to_owned()),
            row("Xdebug", "Not installed".to_owned()),
        ];

        let mut io = SymfonyStyle::new(input, output)?;
        io.table(Vec::new(), rows)?;

        Ok(0)
    }
}

/// `self::isExpired($date) ? ' <error>Expired</>' : ' (<comment>'.
/// self::daysBeforeExpiration($date).'</>)'`.
fn expiration(now: &DateTimeImmutable, date: &str) -> Result<String> {
    // \DateTimeImmutable::createFromFormat('d/m/Y', '01/'.$date)
    let Ok(date) = DateTimeImmutable::create_from_format("d/m/Y", &format!("01/{date}"), None)
    else {
        // isExpired(): false; daysBeforeExpiration(): modify() on false
        return Err(ConsoleError::Thrown(Thrown::new(
            "Error",
            "Call to a member function modify() on bool",
            0,
        )));
    };
    let end = date
        .modify("last day of this month 23:59:59")
        .map_err(date_error)?;
    if now.get_timestamp() > end.get_timestamp()
        || (now.get_timestamp() == end.get_timestamp()
            && now.get_microsecond() > end.get_microsecond())
    {
        return Ok(" <error>Expired</>".to_owned());
    }
    // (new \DateTimeImmutable())->diff(...)->format('in %R%a days')
    let diff = now.diff(&end).map_err(date_error)?;
    Ok(format!(
        " (<comment>in {}{} days</>)",
        if diff.interval.invert { '-' } else { '+' },
        diff.days
    ))
}

fn date_error(e: impl std::fmt::Display) -> ConsoleError {
    ConsoleError::Runtime(e.to_string())
}

fn composer_error(e: &symfony_config::Error) -> ConsoleError {
    ConsoleError::Other {
        class: "OutOfBoundsException".to_owned(),
        message: e.to_string(),
    }
}

/// `formatPath($path, $baseDir)`: `preg_replace('~^'.preg_quote($baseDir,
/// '~').'~', '.', $path)`.
fn format_path(path: &str, base_dir: &str) -> String {
    match path.strip_prefix(base_dir) {
        Some(rest) => format!(".{rest}"),
        None => path.to_owned(),
    }
}

/// `formatFileSize($path)`.
fn format_file_size(path: &str) -> String {
    let path = Path::new(path);
    let size = if path.is_file() {
        // filesize($path) ?: 0
        std::fs::metadata(path).map_or(0, |m| m.len())
    } else {
        if !path.is_dir() {
            return "n/a".to_owned();
        }

        let mut size = 0;
        add_sizes(path, &mut size);
        size
    };

    Helper::format_memory(i64::try_from(size).unwrap_or(i64::MAX))
}

/// The `RecursiveIteratorIterator` over `new RecursiveDirectoryIterator(
/// $path, SKIP_DOTS | FOLLOW_SYMLINKS)` (leaves only): the size of each
/// readable file.
fn add_sizes(directory: &Path, size: &mut u64) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        // FOLLOW_SYMLINKS: a link to a directory is descended into
        if path.is_dir() {
            add_sizes(&path, size);
        } else if std::fs::File::open(&path).is_ok() {
            // $file->isReadable(): $file->getSize()
            *size += std::fs::metadata(&path).map_or(0, |m| m.len());
        }
    }
}

/// The constructor of `AboutCommand` for a container's class registry:
/// `new AboutCommand()`, the command as a PHP object. The metadata the
/// registry already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|_| {
            let command = AboutCommand::command().map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
