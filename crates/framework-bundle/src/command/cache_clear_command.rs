//! Port of Symfony\Bundle\FrameworkBundle\Command\CacheClearCommand.php:
//! `cache:clear`, which clears the cache directories and warms them up
//! again in a temporary directory that then takes their place.
//!
//! The kernel here does not dump its container to a PHP file, so:
//! - "the cache is fresh" (the dumped container file is newer than
//!   `$_SERVER['REQUEST_TIME']`) compares the container's build time
//!   (`container.build_time`) with the kernel's `$_SERVER['REQUEST_TIME']`.
//!   A kernel without it (PHP's CLI always has it: the script's start)
//!   counts as stale, and the cache is warmed up again.
//! - the step that keeps the old container's directory (`$containerDir`,
//!   renamed into the warm-up directory with a `.legacy` marker) has no
//!   directory to move and is left out.
//! - `Preloader::append()` is not ported, as in `cache:warmup`: the
//!   `.preload.php` file it appends to is never written.
//! - the warmers get no `$io` (their timing lines at debug verbosity), as
//!   in `cache:warmup`.
//!
//! The filesystem is [`CacheClearFilesystem`], so that a caller can
//! replace a method (upstream's test subclasses `Filesystem`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/CacheClearCommand.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::reflection::engine::call;
use php2rs_compatibility_tools::value::value::{Object, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::attribute::as_command::AsCommand;
use symfony_console::command::command::{Command, CommandHandler};
use symfony_console::console_events;
use symfony_console::exception::{ConsoleError, Result};
use symfony_console::input::SuggestedValues;
use symfony_console::input::input::Input;
use symfony_console::input::input_option::{InputOption, Shortcut, VALUE_NONE};
use symfony_console::output::output::OutputInterface;
use symfony_console::style::symfony_style::SymfonyStyle;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_filesystem::{Error as FilesystemError, Filesystem};
use symfony_finder::Finder;
use symfony_http_kernel::cache_clearer::CACHE_CLEARER_INTERFACE;
use symfony_http_kernel::cache_warmer::CacheWarmerAggregate;
use symfony_http_kernel::kernel::KernelInterface;

use crate::console::application::{console_error, kernel_of};

/// `CacheClearCommand::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Command\\CacheClearCommand";

/// The `Filesystem` methods `cache:clear` calls. Each one is
/// `Filesystem`'s unless an implementation overrides it.
pub trait CacheClearFilesystem: Send + Sync {
    /// `remove($files)`.
    ///
    /// # Errors
    ///
    /// `IOException` when a file cannot be removed.
    fn remove(&self, files: &[&[u8]]) -> Result<(), FilesystemError> {
        Filesystem.remove(files)
    }

    /// `rename($origin, $target, $overwrite)`.
    ///
    /// # Errors
    ///
    /// `IOException` when the target exists or the rename fails.
    fn rename(&self, origin: &[u8], target: &[u8], overwrite: bool) -> Result<(), FilesystemError> {
        Filesystem.rename(origin, target, overwrite)
    }

    /// `mkdir($dirs)`.
    ///
    /// # Errors
    ///
    /// `IOException` when the directory cannot be made.
    fn mkdir(&self, dir: &[u8]) -> Result<(), FilesystemError> {
        Filesystem.mkdir(dir, 0o777)
    }

    /// `exists($files)`.
    ///
    /// # Errors
    ///
    /// `IOException` for a path that is too long.
    fn exists(&self, file: &[u8]) -> Result<bool, FilesystemError> {
        Filesystem.exists(&[file])
    }

    /// `readFile($filename)`.
    ///
    /// # Errors
    ///
    /// `IOException` when the file cannot be read.
    fn read_file(&self, filename: &[u8]) -> Result<Vec<u8>, FilesystemError> {
        Filesystem.read_file(filename)
    }

    /// `dumpFile($filename, $content)`.
    ///
    /// # Errors
    ///
    /// `IOException` when the file cannot be written.
    fn dump_file(&self, filename: &[u8], content: &[u8]) -> Result<(), FilesystemError> {
        Filesystem.dump_file(filename, content)
    }
}

impl CacheClearFilesystem for Filesystem {}

/// `final class CacheClearCommand extends Command`.
pub struct CacheClearCommand {
    /// The `CacheClearerInterface` object.
    cache_clearer: Object,
    /// `$filesystem`.
    filesystem: Arc<dyn CacheClearFilesystem>,
    application: Option<ApplicationHandle>,
}

impl CacheClearCommand {
    /// `new CacheClearCommand($cacheClearer, $filesystem)`: `cache_clearer`
    /// must hold a `CacheClearerInterface` object.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for another value.
    pub fn command(
        cache_clearer: &Value,
        filesystem: Option<Arc<dyn CacheClearFilesystem>>,
    ) -> Result<Command> {
        let cache_clearer = match cache_clearer {
            Value::Object(o) if o.instance_of(CACHE_CLEARER_INTERFACE) => o.clone(),
            other => {
                return Err(thrown(Thrown::new(
                    "TypeError",
                    format!(
                        "{CLASS}::__construct(): Argument #1 ($cacheClearer) must be of type {CACHE_CLEARER_INTERFACE}, {} given",
                        other.value_name()
                    ),
                    0,
                )));
            }
        };
        Command::with_handler(
            Self {
                cache_clearer,
                filesystem: filesystem.unwrap_or_else(|| Arc::new(Filesystem)),
                application: None,
            },
            None,
        )
    }

    /// Replaces `$filesystem` (upstream's test sets the private property
    /// by reflection).
    pub fn set_filesystem(&mut self, filesystem: Arc<dyn CacheClearFilesystem>) {
        self.filesystem = filesystem;
    }

    fn kernel(&self) -> Result<Arc<dyn KernelInterface>> {
        self.application
            .as_ref()
            .map(ApplicationHandle::application)
            .as_ref()
            .and_then(kernel_of)
            .ok_or_else(|| {
                thrown(Thrown::new(
                    "Error",
                    "Call to undefined method Symfony\\Component\\Console\\Application::getKernel()",
                    0,
                ))
            })
    }

    /// `$this->cacheClearer->clear($cacheDir)`.
    fn clear(&self, cache_dir: &str) -> Result<()> {
        call(&self.cache_clearer, "clear", &[Value::from(cache_dir)]).map_err(thrown)?;
        Ok(())
    }

    /// `warmup($warmupDir, $realBuildDir)`: reboots the kernel in the
    /// warm-up directory.
    fn warmup(kernel: &Arc<dyn KernelInterface>, warmup_dir: &str) -> Result<()> {
        let Some(rebootable) = kernel.as_rebootable() else {
            return Err(thrown(Thrown::new(
                "LogicException",
                "Calling \"cache:clear\" with a kernel that does not implement \"Symfony\\Component\\HttpKernel\\RebootableInterface\" is not supported.",
                0,
            )));
        };
        rebootable
            .reboot(Some(warmup_dir))
            .map_err(|e| console_error(&e))
    }

    /// `warmupOptionals($cacheDir, $warmupDir, $io)`.
    fn warmup_optionals(
        kernel: &Arc<dyn KernelInterface>,
        cache_dir: &str,
        warmup_dir: &str,
    ) -> Result<()> {
        let container = kernel.get_container().map_err(|e| console_error(&e))?;
        let warmer = container
            .get("cache_warmer", InvalidBehavior::Exception)
            .map_err(|e| console_error(&e))?
            .unwrap_or_default();
        let Some(warmer) = warmer
            .as_object()
            .and_then(|o| o.downcast_ref::<CacheWarmerAggregate>())
        else {
            return Err(thrown(Thrown::new(
                "Error",
                format!(
                    "Call to undefined method {}::enableOnlyOptionalWarmers()",
                    warmer.debug_type()
                ),
                0,
            )));
        };
        // non optional warmers already ran during container compilation
        warmer.enable_only_optional_warmers();
        warmer
            .warm_up(cache_dir, Some(warmup_dir), None)
            .map_err(thrown)?;
        Ok(())
    }

    /// `createConsoleDispatcher($container)`: a dispatcher with the
    /// console's error, signal and terminate listeners of the container's
    /// dispatcher.
    fn create_console_dispatcher(
        container: &Arc<dyn ContainerInterface>,
    ) -> Result<EventDispatcher> {
        let dispatcher = EventDispatcher::new();
        let current_dispatcher = if container.has("event_dispatcher") {
            container
                .get("event_dispatcher", InvalidBehavior::Exception)
                .map_err(|e| console_error(&e))?
                .unwrap_or_default()
        } else {
            Value::Null
        };

        let Some(current_dispatcher) = full_dispatcher_of(&current_dispatcher) else {
            return Ok(dispatcher);
        };

        for event_name in [
            console_events::ERROR,
            console_events::SIGNAL,
            console_events::TERMINATE,
        ] {
            for listener in current_dispatcher.get_listeners(event_name) {
                let priority = current_dispatcher
                    .get_listener_priority(event_name, &listener)
                    .unwrap_or(0);
                dispatcher
                    .add_listener(event_name, listener, priority)
                    .map_err(|e| thrown(Thrown::new("BadMethodCallException", e.to_string(), 0)))?;
            }
        }

        Ok(dispatcher)
    }

    /// Fixes the references to the warm-up directory in its files: they
    /// name the real build directory.
    fn replace_warmup_dir(&self, warmup_dir: &str, real_build_dir: &str) -> Result<()> {
        let search = [
            warmup_dir.to_owned(),
            warmup_dir.replace('/', "\\/"),
            warmup_dir.replace('\\', "\\\\"),
        ];
        let replace = real_build_dir.replace('\\', "/");
        let mut finder = Finder::create();
        finder
            .files()
            .r#in(warmup_dir)
            .map_err(|e| thrown(Thrown::new(e.class(), e.to_string(), 0)))?;
        let files = finder
            .get_iterator()
            .map_err(|e| thrown(Thrown::new(e.class(), e.to_string(), 0)))?
            .map(|file| file.map(|f| f.get_pathname().to_vec()))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| thrown(Thrown::new(e.class(), e.to_string(), 0)))?;
        for file in files {
            let (content, count) = str_replace(
                &search,
                replace.as_bytes(),
                self.filesystem.read_file(&file).map_err(filesystem_error)?,
            );
            if count > 0 {
                self.filesystem
                    .dump_file(&file, &content)
                    .map_err(filesystem_error)?;
            }
        }
        Ok(())
    }
}

/// `str_replace($search, $replace, $subject, $count)` with a list of
/// search strings, replaced one after the other.
fn str_replace(search: &[String], replace: &[u8], subject: Vec<u8>) -> (Vec<u8>, usize) {
    let mut subject = subject;
    let mut count = 0;
    for needle in search.iter().map(String::as_bytes) {
        if needle.is_empty() {
            continue;
        }
        let mut result = Vec::with_capacity(subject.len());
        let mut rest = subject.as_slice();
        while let Some(at) = rest.windows(needle.len()).position(|w| w == needle) {
            result.extend_from_slice(&rest[..at]);
            result.extend_from_slice(replace);
            rest = &rest[at + needle.len()..];
            count += 1;
        }
        result.extend_from_slice(rest);
        subject = result;
    }
    (subject, count)
}

/// `var_export($bool, true)`.
const fn var_export(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn thrown(thrown: Thrown) -> ConsoleError {
    ConsoleError::Thrown(thrown)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "used as `map_err(filesystem_error)`"
)]
fn filesystem_error(e: FilesystemError) -> ConsoleError {
    thrown(Thrown::new(
        e.class().name(),
        String::from_utf8_lossy(e.message()).into_owned(),
        0,
    ))
}

/// `substr($dir, 0, -1).(str_ends_with($dir, $last) ? $other : $last)`.
fn sibling_dir(dir: &str, last: char, other: char) -> String {
    let mut sibling = dir.as_bytes()[..dir.len().saturating_sub(1)].to_vec();
    let suffix = if dir.ends_with(last) { other } else { last };
    sibling.push(suffix as u8);
    String::from_utf8_lossy(&sibling).into_owned()
}

/// `isNfs($dir)`: whether the directory is on an NFS or a `VirtualBox`
/// shared folder mount (`/proc/mounts`, read once).
fn is_nfs(dir: &str) -> bool {
    static MOUNTS: OnceLock<Vec<String>> = OnceLock::new();
    let mounts = MOUNTS.get_or_init(|| {
        let Ok(files) = std::fs::read_to_string("/proc/mounts") else {
            return Vec::new();
        };
        let mut mounts = Vec::new();
        for mount in files.split_inclusive('\n') {
            // array_slice(explode(' ', $mount), 1, -3)
            let parts: Vec<&str> = mount.split(' ').collect();
            if parts.len() < 5 {
                continue;
            }
            let mut mount = parts[1..parts.len() - 3].to_vec();
            if !matches!(mount.pop(), Some("vboxsf" | "nfs")) {
                continue;
            }
            mounts.push(format!("{}/", mount.join(" ")));
        }
        mounts
    });
    mounts.iter().any(|mount| dir.starts_with(mount.as_str()))
}

/// `$_SERVER['REQUEST_TIME'] <= filemtime($containerFile) &&
/// filemtime($containerFile) <= time()`, with the container's build time
/// for the file's time.
fn is_fresh(kernel: &Arc<dyn KernelInterface>, container: &Arc<dyn ContainerInterface>) -> bool {
    let Some(request_time) = kernel.server_value("REQUEST_TIME") else {
        return false;
    };
    if !container.has_parameter("container.build_time") {
        return false;
    }
    let Ok(build_time) = container.get_parameter("container.build_time") else {
        return false;
    };
    let build_time = php2rs_compatibility_tools::value::ops::to_int(&build_time);
    php2rs_compatibility_tools::value::ops::to_int(&request_time) <= build_time
        && build_time <= php2rs_compatibility_tools::value::clock::time()
}

fn string_parameter(container: &Arc<dyn ContainerInterface>, name: &str) -> Result<String> {
    let value = container
        .get_parameter(name)
        .map_err(|e| console_error(&e))?;
    Ok(value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned()))
}

impl CommandHandler for CacheClearCommand {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn attribute(&self) -> Option<AsCommand> {
        Some(AsCommand::with(
            "cache:clear",
            Some("Clear the cache"),
            &[],
            false,
            None,
            &[],
        ))
    }

    fn configure(&mut self, command: &mut Command) -> Result<()> {
        command.set_definition_items(vec![
            InputOption::new(
                "no-warmup",
                Shortcut::None,
                Some(VALUE_NONE),
                "Do not warm up the cache",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
            InputOption::new(
                "no-optional-warmers",
                Shortcut::None,
                Some(VALUE_NONE),
                "Skip optional cache warmers (faster)",
                Value::Null,
                SuggestedValues::None,
            )?
            .into(),
        ])?;
        command.set_help(concat!(
            "The <info>%command.name%</info> command clears and warms up the application cache for a given environment\n",
            "and debug mode:\n",
            "\n",
            "  <info>%command.invocation% --env=dev</info>\n",
            "  <info>%command.invocation% --env=prod --no-debug</info>",
        ));
        Ok(())
    }

    fn set_application(&mut self, application: Option<&ApplicationHandle>) {
        self.application = application.cloned();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "mirrors the upstream method, step by step"
    )]
    fn execute(
        &mut self,
        _command: &mut Command,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<i64> {
        let no_warmup = input.get_option("no-warmup")?.is_truthy();
        let no_optional_warmers = input.get_option("no-optional-warmers")?.is_truthy();
        let verbose = output.is_verbose();
        let fs = Arc::clone(&self.filesystem);
        let mut io = SymfonyStyle::new(input, output)?;
        let bytes = str::as_bytes;

        let kernel = self.kernel()?;
        let container = kernel.get_container().map_err(|e| console_error(&e))?;
        // resolve the console listeners now, the container they are loaded from is about to be cleared
        let dispatcher = Self::create_console_dispatcher(&container)?;
        let real_cache_dir = string_parameter(&container, "kernel.cache_dir")?;
        let real_build_dir = if container.has_parameter("kernel.build_dir") {
            string_parameter(&container, "kernel.build_dir")?
        } else {
            real_cache_dir.clone()
        };
        // the old cache dir name must not be longer than the real one to avoid exceeding
        // the maximum length of a directory or file path within it (esp. Windows MAX_PATH)
        let old_cache_dir = sibling_dir(&real_cache_dir, '~', '+');
        fs.remove(&[bytes(&old_cache_dir)])
            .map_err(filesystem_error)?;

        if !symfony_lock::php::is_writable(&real_cache_dir) {
            return Err(ConsoleError::Runtime(format!(
                "Unable to write in the \"{real_cache_dir}\" directory."
            )));
        }

        let use_build_dir = real_build_dir != real_cache_dir;
        let old_build_dir = sibling_dir(&real_build_dir, '~', '+');
        if use_build_dir {
            fs.remove(&[bytes(&old_build_dir)])
                .map_err(filesystem_error)?;

            if !symfony_lock::php::is_writable(&real_build_dir) {
                return Err(ConsoleError::Runtime(format!(
                    "Unable to write in the \"{real_build_dir}\" directory."
                )));
            }

            if is_nfs(&real_cache_dir) {
                fs.remove(&[bytes(&real_cache_dir)])
                    .map_err(filesystem_error)?;
            } else {
                fs.rename(bytes(&real_cache_dir), bytes(&old_cache_dir), false)
                    .map_err(filesystem_error)?;
            }
            fs.mkdir(bytes(&real_cache_dir)).map_err(filesystem_error)?;
        }

        io.comment(&[&format!(
            "Clearing the cache for the <info>{}</info> environment with debug <info>{}</info>",
            kernel.get_environment(),
            var_export(kernel.is_debug())
        )])?;
        if use_build_dir {
            self.clear(&real_build_dir)?;
        }
        self.clear(&real_cache_dir)?;

        // The current event dispatcher is stale, let's not use it anymore
        if let Some(application) = &self.application {
            application
                .application()
                .set_dispatcher(Arc::new(dispatcher));
        }

        // the warmup cache dir name must have the same length as the real one
        // to avoid the many problems in serialized resources files
        let warmup_dir = sibling_dir(&real_build_dir, '_', '-');

        if verbose && fs.exists(bytes(&warmup_dir)).map_err(filesystem_error)? {
            io.comment(&["Clearing outdated warmup directory..."])?;
        }
        fs.remove(&[bytes(&warmup_dir)]).map_err(filesystem_error)?;

        if is_fresh(&kernel, &container) {
            if verbose {
                io.comment(&["Cache is fresh."])?;
            }
            if !no_warmup && !no_optional_warmers {
                if verbose {
                    io.comment(&["Warming up optional cache..."])?;
                }
                Self::warmup_optionals(&kernel, &real_cache_dir, &real_build_dir)?;
            }
        } else {
            fs.mkdir(bytes(&warmup_dir)).map_err(filesystem_error)?;

            if !no_warmup {
                if verbose {
                    io.comment(&["Warming up cache..."])?;
                }
                Self::warmup(&kernel, &warmup_dir)?;

                if !no_optional_warmers {
                    if verbose {
                        io.comment(&["Warming up optional cache..."])?;
                    }
                    let cache_dir = if use_build_dir {
                        &real_cache_dir
                    } else {
                        &warmup_dir
                    };
                    Self::warmup_optionals(&kernel, cache_dir, &warmup_dir)?;
                }

                // fix references to cached files with the real cache directory name
                self.replace_warmup_dir(&warmup_dir, &real_build_dir)?;
            }

            if is_nfs(&real_build_dir) {
                io.note(&["For better performance, you should move the cache and log directories to a non-shared folder of the VM."])?;
                fs.remove(&[bytes(&real_build_dir)])
                    .map_err(filesystem_error)?;
            } else {
                fs.rename(bytes(&real_build_dir), bytes(&old_build_dir), false)
                    .map_err(filesystem_error)?;
            }

            // Under load, a concurrent request can boot the kernel and rebuild the cache
            // in $realBuildDir while it is moved aside above. Drop that partial rebuild,
            // the warmed-up directory supersedes it.
            fs.remove(&[bytes(&real_build_dir)])
                .map_err(filesystem_error)?;

            fs.rename(bytes(&warmup_dir), bytes(&real_build_dir), false)
                .map_err(filesystem_error)?;

            if verbose {
                io.comment(&["Removing old build and cache directory..."])?;
            }

            if use_build_dir && let Err(e) = fs.remove(&[bytes(&old_build_dir)]) {
                if !e.is_io() {
                    return Err(filesystem_error(e));
                }
                if verbose {
                    io.warning(&[&String::from_utf8_lossy(e.message())])?;
                }
            }

            if let Err(e) = fs.remove(&[bytes(&old_cache_dir)]) {
                if !e.is_io() {
                    return Err(filesystem_error(e));
                }
                if verbose {
                    io.warning(&[&String::from_utf8_lossy(e.message())])?;
                }
            }
        }

        if verbose {
            io.comment(&["Finished"])?;
        }

        io.success(&[&format!(
            "Cache for the \"{}\" environment (debug={}) was successfully cleared.",
            kernel.get_environment(),
            var_export(kernel.is_debug())
        )])?;

        Ok(0)
    }
}

/// The constructor of `CacheClearCommand` for a container's class
/// registry: `new CacheClearCommand($cacheClearer, $filesystem)`, the
/// command as a PHP object (the filesystem is `Filesystem`). The metadata
/// the registry already has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(|| ClassMetadata::class(CLASS), |c| (*c).clone())
        .with_constructor(|arguments: &PhpArray| {
            let cache_clearer = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("cacheClearer")))
                .cloned()
                .unwrap_or_default();
            let command = CacheClearCommand::command(&cache_clearer, None)
                .map_err(|e| Error::new(ErrorKind::Other(e.class().to_owned()), e.message()))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(class);
}
