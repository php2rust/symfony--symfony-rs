//! Port of Symfony\Component\HttpKernel\DataCollector\ConfigDataCollector.php:
//! the Symfony version and its maintenance dates, the kernel's environment,
//! debug flag and bundles, and the PHP runtime.
//!
//! What PHP reads of its own runtime (`PHP_VERSION`, `PHP_INT_SIZE`, the
//! intl locale, the Xdebug, `APCu` and `OPcache` extensions, `PHP_SAPI`) is a
//! [`Runtime`]: by default the one the port reproduces (PHP 8.4.27, 64
//! bits, `cli`, without intl, Xdebug, `APCu` and `OPcache`), the same facts
//! `FrameworkBundle`'s `about` command shows. `runner_class` is `null`: no
//! Symfony Runtime runner calls a Rust kernel (`debug_backtrace()` finds
//! none).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DataCollector/ConfigDataCollector.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_var_dumper::caster::class_stub;

use super::{DataCollector, DataCollectorInterface, LateDataCollectorInterface};
use crate::bundle::BundleAdapter;
use crate::exception::Throwable;
use crate::kernel::{END_OF_LIFE, END_OF_MAINTENANCE, EXTRA_VERSION, MAJOR_VERSION, MINOR_VERSION};
use crate::profiler::ProfiledCollector;
use crate::profiler::collector::optional_string;
use crate::template_getters;

/// The collector's class.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DataCollector\\ConfigDataCollector";

/// What the collector reads of the kernel (`setKernel()`).
pub trait KernelInfo: Send + Sync {
    /// `getEnvironment()`.
    fn environment(&self) -> String;

    /// `isDebug()`.
    fn debug(&self) -> bool;

    /// `getBundles()`: each bundle's name and class (the inner bundle's of a
    /// `BundleAdapter`).
    fn bundles(&self) -> Vec<(String, String)>;
}

impl<T: symfony_dependency_injection::kernel::KernelInterface + ?Sized> KernelInfo for T {
    fn environment(&self) -> String {
        self.get_environment()
    }

    fn debug(&self) -> bool {
        self.is_debug()
    }

    fn bundles(&self) -> Vec<(String, String)> {
        self.get_bundles()
            .into_iter()
            .map(|(name, bundle)| {
                let adapter = bundle
                    .as_any()
                    .and_then(<dyn Any>::downcast_ref::<BundleAdapter>);
                let class = adapter.map_or_else(
                    || bundle.class().to_owned(),
                    |adapter| adapter.get_inner_bundle().class().to_owned(),
                );
                (name, class)
            })
            .collect()
    }
}

/// The PHP runtime the collector reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Runtime {
    /// `PHP_VERSION`.
    pub php_version: String,
    /// `PHP_INT_SIZE`.
    pub php_int_size: i64,
    /// `\Locale::getDefault()`, `None` without intl.
    pub intl_locale: Option<String>,
    /// The Xdebug mode (`XDEBUG_MODE` or `xdebug.mode`), `None` without
    /// the extension.
    pub xdebug_mode: Option<String>,
    /// `apc.enabled`, `None` without `APCu`.
    pub apcu_enabled: Option<bool>,
    /// `opcache.enable`, `None` without `OPcache`.
    pub opcache_enabled: Option<bool>,
    /// `PHP_SAPI`.
    pub sapi: String,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            php_version: "8.4.27".to_owned(),
            php_int_size: 8,
            intl_locale: None,
            xdebug_mode: None,
            apcu_enabled: None,
            opcache_enabled: None,
            sapi: "cli".to_owned(),
        }
    }
}

/// `ConfigDataCollector` (a `LateDataCollectorInterface`).
#[derive(Clone, Default)]
pub struct ConfigDataCollector {
    base: DataCollector,
    kernel: Option<Arc<dyn KernelInfo>>,
    runtime: Runtime,
}

impl std::fmt::Debug for ConfigDataCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigDataCollector")
            .field("data", &self.base.data)
            .finish_non_exhaustive()
    }
}

/// `\DateTimeImmutable::createFromFormat('d/m/Y', '01/'.$date)`.
fn month_of(date: &str) -> Option<DateTimeImmutable> {
    DateTimeImmutable::create_from_format("d/m/Y", &format!("01/{date}"), None).ok()
}

/// `$date->format('F Y')`.
fn month_name(date: &str) -> Value {
    month_of(date).map_or(Value::Bool(false), |d| Value::from(d.format("F Y")))
}

/// `'Enabled'`, `'Not enabled'` or `'Not installed'` for an extension's
/// switch.
fn status(enabled: Option<bool>) -> &'static str {
    match enabled {
        Some(true) => "Enabled",
        Some(false) => "Not enabled",
        None => "Not installed",
    }
}

impl ConfigDataCollector {
    /// `new ConfigDataCollector()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The collector, reporting `runtime` as PHP's.
    #[must_use]
    pub fn with_runtime(mut self, runtime: Runtime) -> Self {
        self.runtime = runtime;
        self
    }

    /// The collector made again from its `__serialize()` data.
    pub fn from_serialized(data: &PhpArray) -> Self {
        let mut collector = Self::new();
        collector.base.unserialize(data);
        collector
    }

    /// `setKernel($kernel)`.
    pub fn set_kernel(&mut self, kernel: Arc<dyn KernelInfo>) {
        self.kernel = Some(kernel);
    }

    fn data(&self, key: &str) -> Value {
        match &self.base.data {
            Value::Array(data) => data.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
            other => {
                let key = Key::from(key);
                symfony_var_dumper::Data::from_value(other)
                    .filter(|d| d.isset(&key))
                    .map_or(Value::Null, |d| d.get(&key))
            }
        }
    }

    fn string(&self, key: &str) -> String {
        self.data(key)
            .to_php_string()
            .map_or_default(|s| s.to_string_lossy().into_owned())
    }

    /// `getToken()`.
    pub fn get_token(&self) -> Option<String> {
        match self.data("token") {
            Value::Null => None,
            token => token
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned()),
        }
    }

    /// `getSymfonyVersion()`.
    pub fn get_symfony_version(&self) -> Value {
        self.data("symfony_version")
    }

    /// `getSymfonyState()`: `unknown`, `dev`, `stable`, `eom` or `eol`.
    pub fn get_symfony_state(&self) -> String {
        self.string("symfony_state")
    }

    /// `getSymfonyMinorVersion()`.
    pub fn get_symfony_minor_version(&self) -> String {
        self.string("symfony_minor_version")
    }

    /// `isSymfonyLts()`.
    pub fn is_symfony_lts(&self) -> bool {
        self.data("symfony_lts").is_truthy()
    }

    /// `getSymfonyEom()`.
    pub fn get_symfony_eom(&self) -> String {
        self.string("symfony_eom")
    }

    /// `getSymfonyEol()`.
    pub fn get_symfony_eol(&self) -> String {
        self.string("symfony_eol")
    }

    /// `getPhpVersion()`.
    pub fn get_php_version(&self) -> String {
        self.string("php_version")
    }

    /// `getPhpVersionExtra()`.
    pub fn get_php_version_extra(&self) -> Option<String> {
        match self.data("php_version_extra") {
            Value::Null => None,
            extra => extra
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned()),
        }
    }

    /// `getPhpArchitecture()`.
    pub fn get_php_architecture(&self) -> i64 {
        php2rs_compatibility_tools::value::numeric::int_cast(&self.data("php_architecture"))
    }

    /// `getPhpIntlLocale()`.
    pub fn get_php_intl_locale(&self) -> String {
        self.string("php_intl_locale")
    }

    /// `getPhpTimezone()`.
    pub fn get_php_timezone(&self) -> String {
        self.string("php_timezone")
    }

    /// `getEnv()`.
    pub fn get_env(&self) -> String {
        self.string("env")
    }

    /// `isDebug()`: `true`/`false`, or `'n/a'` without a kernel.
    pub fn is_debug(&self) -> Value {
        self.data("debug")
    }

    /// `hasXdebug()`.
    pub fn has_xdebug(&self) -> bool {
        self.data("xdebug_enabled").is_truthy()
    }

    /// `getXdebugStatus()`.
    pub fn get_xdebug_status(&self) -> String {
        self.string("xdebug_status")
    }

    /// `hasApcu()`.
    pub fn has_apcu(&self) -> bool {
        self.data("apcu_enabled").is_truthy()
    }

    /// `getApcuStatus()`.
    pub fn get_apcu_status(&self) -> String {
        self.string("apcu_status")
    }

    /// `hasZendOpcache()`.
    pub fn has_zend_opcache(&self) -> bool {
        self.data("zend_opcache_enabled").is_truthy()
    }

    /// `getZendOpcacheStatus()`.
    pub fn get_zend_opcache_status(&self) -> String {
        self.string("zend_opcache_status")
    }

    /// `getBundles()`.
    pub fn get_bundles(&self) -> Value {
        self.data("bundles")
    }

    /// `getSapiName()`.
    pub fn get_sapi_name(&self) -> String {
        self.string("sapi_name")
    }

    /// `getRunnerClass()`.
    pub fn get_runner_class(&self) -> Option<String> {
        match self.data("runner_class") {
            Value::Null => None,
            class => class
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned()),
        }
    }

    /// `determineSymfonyState()`.
    fn determine_symfony_state() -> &'static str {
        let now = DateTimeImmutable::now();
        let last_day =
            |date: &str| month_of(date).and_then(|d| d.modify("last day of this month").ok());
        let after = |date: Option<DateTimeImmutable>| {
            date.is_some_and(|date| {
                (now.get_timestamp(), now.get_microsecond())
                    > (date.get_timestamp(), date.get_microsecond())
            })
        };
        if after(last_day(END_OF_LIFE)) {
            "eol"
        } else if after(last_day(END_OF_MAINTENANCE)) {
            "eom"
        } else if !EXTRA_VERSION.is_empty() {
            "dev"
        } else {
            "stable"
        }
    }
}

/// `InstalledVersions::getPrettyVersion('symfony/http-kernel') ??
/// InstalledVersions::getPrettyVersion('symfony/symfony')`.
fn symfony_version() -> Value {
    ["symfony/http-kernel", "symfony/symfony"]
        .into_iter()
        .find_map(|package| {
            symfony_config::composer::get_pretty_version(package)
                .ok()
                .flatten()
        })
        .map_or(Value::Null, Value::from)
}

/// `preg_match('~^(\d+(?:\.\d+)*)(.+)?$~', $version, $matches)` with
/// `isset($matches[2])`: the version number and what follows it.
fn split_php_version(version: &str) -> Option<(&str, &str)> {
    let numeric_end = version
        .char_indices()
        .scan(false, |after_dot, (i, c)| {
            if c.is_ascii_digit() {
                *after_dot = false;
                Some(Some(i + 1))
            } else if '.' == c && !*after_dot && i > 0 {
                *after_dot = true;
                Some(None)
            } else {
                None
            }
        })
        .flatten()
        .last()?;
    (numeric_end < version.len()).then(|| (&version[..numeric_end], &version[numeric_end..]))
}

impl LateDataCollectorInterface for ConfigDataCollector {
    /// `lateCollect()`: what does not depend on the request, then the data
    /// as a `Data` clone.
    fn late_collect(&mut self) {
        // `$this->data += [...]`; data that is a `Data` is complete
        let Value::Array(mut data) = self.base.data.clone() else {
            return;
        };
        let runtime = &self.runtime;
        let xdebug_status = match &runtime.xdebug_mode {
            None => "Not installed".to_owned(),
            Some(mode) if !mode.is_empty() && "off" != mode => format!("Enabled ({mode})"),
            Some(_) => "Not enabled".to_owned(),
        };

        data.insert("symfony_version", symfony_version());
        data.insert(
            "symfony_minor_version",
            Value::from(format!("{MAJOR_VERSION}.{MINOR_VERSION}")),
        );
        data.insert("symfony_lts", Value::Bool(4 == MINOR_VERSION));
        data.insert(
            "symfony_state",
            Value::from(Self::determine_symfony_state()),
        );
        data.insert("symfony_eom", month_name(END_OF_MAINTENANCE));
        data.insert("symfony_eol", month_name(END_OF_LIFE));
        data.insert(
            "env",
            self.kernel
                .as_ref()
                .map_or_else(|| Value::from("n/a"), |k| Value::from(k.environment())),
        );
        data.insert(
            "debug",
            self.kernel
                .as_ref()
                .map_or_else(|| Value::from("n/a"), |k| Value::Bool(k.debug())),
        );
        data.insert("php_version", Value::from(runtime.php_version.as_str()));
        data.insert("php_architecture", Value::Int(runtime.php_int_size * 8));
        data.insert("xdebug_enabled", Value::Bool(runtime.xdebug_mode.is_some()));
        data.insert("xdebug_status", Value::from(xdebug_status));
        data.insert(
            "apcu_enabled",
            Value::Bool(runtime.apcu_enabled == Some(true)),
        );
        data.insert("apcu_status", Value::from(status(runtime.apcu_enabled)));
        data.insert(
            "zend_opcache_enabled",
            Value::Bool(runtime.opcache_enabled == Some(true)),
        );
        data.insert(
            "zend_opcache_status",
            Value::from(status(runtime.opcache_enabled)),
        );
        let mut bundles = PhpArray::new();
        if let Some(kernel) = &self.kernel {
            for (name, class) in kernel.bundles() {
                bundles.insert(name.as_str(), Value::Object(class_stub::new(&class)));
            }
        }
        data.insert("bundles", Value::Array(bundles));
        data.insert("sapi_name", Value::from(runtime.sapi.as_str()));
        data.insert("runner_class", Value::Null);

        if let Some((number, extra)) = split_php_version(&runtime.php_version) {
            data.insert("php_version", Value::from(number));
            data.insert("php_version_extra", Value::from(extra));
        }

        self.base.data = self.base.clone_var(&Value::Array(data)).to_value();
    }
}

impl DataCollectorInterface for ConfigDataCollector {
    fn collect(&mut self, _request: &Request, response: &Response, _exception: Option<&Throwable>) {
        let runtime = &self.runtime;
        let mut data = PhpArray::new();
        data.insert(
            "token",
            response
                .headers()
                .get("X-Debug-Token", None)
                .map_or(Value::Null, Value::String),
        );
        data.insert(
            "php_intl_locale",
            Value::from(
                runtime
                    .intl_locale
                    .as_deref()
                    .filter(|l| !l.is_empty())
                    .unwrap_or("n/a"),
            ),
        );
        data.insert(
            "php_timezone",
            Value::from(php2rs_compatibility_tools::date::date_default_timezone_get().get_name()),
        );
        self.base.data = Value::Array(data);
    }

    fn get_name(&self) -> String {
        "config".to_owned()
    }

    fn reset(&mut self) {
        self.base.data = Value::Array(PhpArray::new());
    }
}

impl ProfiledCollector for ConfigDataCollector {
    fn class(&self) -> &str {
        CLASS
    }

    template_getters! { self, _arguments;
        "getToken" => optional_string(self.get_token()),
        "getSymfonyVersion" => self.get_symfony_version(),
        "getSymfonyState" => Value::from(self.get_symfony_state().as_str()),
        "getSymfonyMinorVersion" => Value::from(self.get_symfony_minor_version().as_str()),
        "isSymfonyLts" => Value::Bool(self.is_symfony_lts()),
        "getSymfonyEom" => Value::from(self.get_symfony_eom().as_str()),
        "getSymfonyEol" => Value::from(self.get_symfony_eol().as_str()),
        "getPhpVersion" => Value::from(self.get_php_version().as_str()),
        "getPhpVersionExtra" => optional_string(self.get_php_version_extra()),
        "getPhpArchitecture" => Value::Int(self.get_php_architecture()),
        "getPhpIntlLocale" => Value::from(self.get_php_intl_locale().as_str()),
        "getPhpTimezone" => Value::from(self.get_php_timezone().as_str()),
        "getEnv" => Value::from(self.get_env().as_str()),
        "isDebug" => self.is_debug(),
        "hasXdebug" => Value::Bool(self.has_xdebug()),
        // function_exists('xdebug_info'): no Xdebug in a Rust process
        "hasXdebugInfo" => Value::Bool(false),
        "getXdebugStatus" => Value::from(self.get_xdebug_status().as_str()),
        "hasApcu" => Value::Bool(self.has_apcu()),
        "getApcuStatus" => Value::from(self.get_apcu_status().as_str()),
        "hasZendOpcache" => Value::Bool(self.has_zend_opcache()),
        "getZendOpcacheStatus" => Value::from(self.get_zend_opcache_status().as_str()),
        "getBundles" => self.get_bundles(),
        "getSapiName" => Value::from(self.get_sapi_name().as_str()),
        "getRunnerClass" => optional_string(self.get_runner_class()),
    }

    fn serialize(&self) -> PhpArray {
        self.base.serialize()
    }

    fn clone_collector(&self) -> Box<dyn ProfiledCollector> {
        Box::new(self.clone())
    }

    fn late_collect(&mut self) -> bool {
        LateDataCollectorInterface::late_collect(self);
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
