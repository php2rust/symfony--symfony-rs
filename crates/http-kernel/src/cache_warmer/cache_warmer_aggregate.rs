//! Port of Symfony\Component\HttpKernel\CacheWarmer\CacheWarmerAggregate.php:
//! runs several cache warmers, the optional ones only when enabled, and
//! returns the files and classes to preload.
//!
//! The warmers are PHP values (an array, a `RewindableGenerator` or a
//! `\Traversable`), each called by method name (`isOptional()`,
//! `warmUp()`), as the container gives them. `$io` is a `SymfonyStyle`
//! object called the same way.
//!
//! In debug, the deprecations triggered while warming
//! (`trigger_deprecation()`) are added to the deprecation log, as PHP's
//! error handler collects them. A Rust deprecation has no file, line or
//! trace: they are `""`, `0` and `[]`. Upstream skips the collection under
//! PHPUnit (`PHPUNIT_COMPOSER_INSTALL`), which Rust has no counterpart of.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel CacheWarmer/CacheWarmerAggregate.php

use std::fs::OpenOptions;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::argument::RewindableGenerator;

/// `Symfony\Component\HttpKernel\CacheWarmer\CacheWarmerAggregate`.
pub const CACHE_WARMER_AGGREGATE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerAggregate";

/// `E_USER_DEPRECATED`.
const E_USER_DEPRECATED: i64 = 16384;

/// `CacheWarmerAggregate`.
pub struct CacheWarmerAggregate {
    warmers: Value,
    debug: bool,
    deprecation_logs_filepath: Option<String>,
    optionals_enabled: AtomicBool,
    only_optionals_enabled: AtomicBool,
}

impl std::fmt::Debug for CacheWarmerAggregate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheWarmerAggregate")
            .field("debug", &self.debug)
            .field("deprecation_logs_filepath", &self.deprecation_logs_filepath)
            .finish_non_exhaustive()
    }
}

fn thrown(class: &str, message: impl Into<PhpString>) -> Thrown {
    Thrown::new(class, message, 0)
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(o) = object else {
        return Err(thrown(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
        ));
    };
    o.call_method(method, arguments).unwrap_or_else(|| {
        Err(thrown(
            "Error",
            format!("Call to undefined method {}::{method}()", o.class()),
        ))
    })
}

/// `foreach ($iterable as $value)`: the values.
fn values(iterable: &Value) -> Result<Vec<Value>, Thrown> {
    match iterable {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        Value::Object(object) => {
            if let Some(generator) = object.downcast_ref::<RewindableGenerator>() {
                return generator
                    .get_iterator()
                    .map(|pair| {
                        pair.map(|(_, value)| value)
                            .map_err(|e| Thrown::new(e.class(), e.message(), e.code()))
                    })
                    .collect();
            }
            match object.traverse() {
                Some(pairs) => Ok(pairs?.into_iter().map(|(_, value)| value).collect()),
                None => Ok(Vec::new()),
            }
        }
        _ => Ok(Vec::new()),
    }
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

fn is_dir(path: &str) -> bool {
    php2rs_compatibility_tools::value::path::to_path(path.as_bytes()).is_some_and(|p| p.is_dir())
}

fn is_file(path: &str) -> bool {
    php2rs_compatibility_tools::value::path::to_path(path.as_bytes()).is_some_and(|p| p.is_file())
}

impl CacheWarmerAggregate {
    /// `new CacheWarmerAggregate($warmers, $debug, $deprecationLogsFilepath)`.
    pub fn new(warmers: Value, debug: bool, deprecation_logs_filepath: Option<String>) -> Self {
        Self {
            warmers,
            debug,
            deprecation_logs_filepath,
            optionals_enabled: AtomicBool::new(false),
            only_optionals_enabled: AtomicBool::new(false),
        }
    }

    /// `enableOptionalWarmers()`.
    pub fn enable_optional_warmers(&self) {
        self.optionals_enabled.store(true, Ordering::Relaxed);
    }

    /// `enableOnlyOptionalWarmers()`.
    pub fn enable_only_optional_warmers(&self) {
        self.only_optionals_enabled.store(true, Ordering::Relaxed);
        self.optionals_enabled.store(true, Ordering::Relaxed);
    }

    /// `isOptional()`.
    pub const fn is_optional() -> bool {
        false
    }

    /// `warmUp($cacheDir, $buildDir, $io)`: the files and classes to
    /// preload, each once.
    pub fn warm_up(
        &self,
        cache_dir: &str,
        build_dir: Option<&str>,
        io: Option<&Value>,
    ) -> Result<Vec<String>, Thrown> {
        let collect_deprecations = self.debug;
        if !collect_deprecations {
            return self.run(cache_dir, build_dir, io);
        }

        // message => [type, message, file, line, trace, count]
        let (result, deprecations) =
            symfony_deprecation_contracts::collect(|| self.run(cache_dir, build_dir, io));
        let mut collected: Vec<(Vec<u8>, i64)> = Vec::new();
        for deprecation in deprecations {
            match collected
                .iter_mut()
                .find(|(m, _)| *m == deprecation.message)
            {
                Some((_, count)) => *count += 1,
                None => collected.push((deprecation.message, 1)),
            }
        }
        self.write_deprecation_logs(&collected)?;
        result
    }

    fn run(
        &self,
        cache_dir: &str,
        build_dir: Option<&str>,
        io: Option<&Value>,
    ) -> Result<Vec<String>, Thrown> {
        let optionals_enabled = self.optionals_enabled.load(Ordering::Relaxed);
        let only_optionals_enabled = self.only_optionals_enabled.load(Ordering::Relaxed);
        let mut preload: Vec<String> = Vec::new();
        for warmer in values(&self.warmers)? {
            if !optionals_enabled && call(&warmer, "isOptional", &[])?.is_truthy() {
                continue;
            }
            if only_optionals_enabled && !call(&warmer, "isOptional", &[])?.is_truthy() {
                continue;
            }

            let start = Instant::now();
            let build = build_dir.map_or(Value::Null, Value::from);
            let warmed = call(&warmer, "warmUp", &[Value::from(cache_dir), build])?;
            let class = match &warmer {
                Value::Object(o) => o.class().to_owned(),
                _ => String::new(),
            };
            for item in values(&warmed)? {
                let item = string_of(&item);
                let in_cache =
                    item.as_bytes()
                        .starts_with(&php2rs_compatibility_tools::value::path::dirname(
                            cache_dir.as_bytes(),
                        ));
                let in_build = build_dir.is_some_and(|b| {
                    !b.is_empty()
                        && item.as_bytes().starts_with(
                            &php2rs_compatibility_tools::value::path::dirname(b.as_bytes()),
                        )
                });
                if is_dir(&item) || (in_cache && !is_file(&item)) || (in_build && !is_file(&item)) {
                    return Err(thrown(
                        "LogicException",
                        format!(
                            "\"{class}::warmUp()\" should return a list of files or classes but \"{item}\" is none of them."
                        ),
                    ));
                }
                preload.push(item);
            }

            if let Some(io) = io
                && !io.is_null()
                && call(io, "isDebug", &[])?.is_truthy()
            {
                let ms = 1000.0 * start.elapsed().as_secs_f64();
                call(
                    io,
                    "info",
                    &[Value::from(format!("\"{class}\" completed in {ms:.2}ms."))],
                )?;
            }
        }

        let mut unique: Vec<String> = Vec::new();
        for item in preload {
            if !unique.contains(&item) {
                unique.push(item);
            }
        }
        Ok(unique)
    }

    /// The `finally` block: the collected deprecations merged into the
    /// log file's (`unserialize()`d without classes), written back.
    fn write_deprecation_logs(&self, collected: &[(Vec<u8>, i64)]) -> Result<(), Thrown> {
        let path = self.deprecation_logs_filepath.clone().unwrap_or_default();
        if path.is_empty() {
            return Err(thrown("ValueError", "Path cannot be empty"));
        }
        let Some(file_path) = php2rs_compatibility_tools::value::path::to_path(path.as_bytes())
        else {
            return Ok(());
        };
        // fopen($path, 'c+'): a failure is a warning and nothing written.
        let Ok(mut h) = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&file_path)
        else {
            return Ok(());
        };
        let io_error = |e: std::io::Error| thrown("ErrorException", e.to_string());
        h.lock().map_err(io_error)?;

        let mut contents = Vec::new();
        h.read_to_end(&mut contents).map_err(io_error)?;
        let previous = unserialize(&contents, &Classes::default(), &Registry::empty());

        let mut logs = PhpArray::new();
        if let Some(Value::Array(previous)) = previous {
            for value in previous.values() {
                logs.push(value.clone()).map_err(|_| {
                    thrown(
                        "Error",
                        "Cannot add element to the array as the next element is already occupied",
                    )
                })?;
            }
        }
        for (message, count) in collected {
            let mut log = PhpArray::new();
            log.insert("type", Value::Int(E_USER_DEPRECATED));
            log.insert("message", Value::String(PhpString::from(message.clone())));
            log.insert("file", Value::from(""));
            log.insert("line", Value::Int(0));
            log.insert("trace", Value::Array(PhpArray::new()));
            log.insert("count", Value::Int(*count));
            logs.insert(
                Key::from(PhpString::from(message.clone())),
                Value::Array(log),
            );
        }
        let serialized = serialize(&Value::Array(PhpArray::list(logs.values().cloned())));

        h.set_len(0).map_err(io_error)?;
        h.seek(SeekFrom::Start(0)).map_err(io_error)?;
        h.write_all(serialized.as_bytes()).map_err(io_error)?;
        h.unlock().map_err(io_error)?;
        Ok(())
    }
}

/// The PHP-object side: `$cacheWarmer->warmUp(...)` and the others, by name.
impl PhpObject for CacheWarmerAggregate {
    fn class(&self) -> &str {
        CACHE_WARMER_AGGREGATE
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            CACHE_WARMER_AGGREGATE,
            super::CACHE_WARMER_INTERFACE,
            super::WARMABLE_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "enableOptionalWarmers",
            "enableOnlyOptionalWarmers",
            "warmUp",
            "isOptional",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "enableoptionalwarmers" => {
                self.enable_optional_warmers();
                Ok(Value::Null)
            }
            "enableonlyoptionalwarmers" => {
                self.enable_only_optional_warmers();
                Ok(Value::Null)
            }
            "isoptional" => Ok(Value::Bool(Self::is_optional())),
            "warmup" => {
                let cache_dir = arguments.first().map_or_else(String::new, string_of);
                let build_dir = arguments.get(1).filter(|v| !v.is_null()).map(string_of);
                self.warm_up(&cache_dir, build_dir.as_deref(), arguments.get(2))
                    .map(|items| Value::Array(PhpArray::list(items.into_iter().map(Value::from))))
            }
            _ => return None,
        })
    }
}
