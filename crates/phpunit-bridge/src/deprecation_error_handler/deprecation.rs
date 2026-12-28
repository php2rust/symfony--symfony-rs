//! Port of `Symfony\Bridge\PhpUnit\DeprecationErrorHandler\Deprecation`:
//! one deprecation, where it was triggered from (the class and method, the
//! debug class loader, a PHPUnit listener's serialized report) and whether
//! it is the project's own (self), from its direct dependencies (direct) or
//! from dependencies of dependencies (indirect).
//!
//! PHP's `debug_backtrace()` array becomes a vector of [`Frame`]s, its
//! `args` a list of [`Arg`]s.
//!
//! PHP finds the vendor directories and the project's source directories
//! from Composer's autoloaders (the `ComposerAutoloaderInit*` classes,
//! `vendor/composer/installed.json` and the loaders' prefixes), and class
//! files, internal classes and PHPUnit groups by reflection. Rust has
//! none of these, so they are process-wide configuration here:
//! [`register_composer_autoloader`] stands in for a Composer autoloader,
//! [`register_vendor_dir`] for the other vendor directories PHP adds (the
//! bridge's `Legacy` directory, the debug class loader's directory),
//! [`register_class_file`] for `ReflectionClass::getFileName()` and
//! [`register_test_groups`] for PHPUnit's `@group` metadata. Classes are
//! looked up in the `symfony_php_classes` class table (`isInternal()`,
//! parents, interfaces, methods); a class nobody declared there is taken
//! as a user class whose methods are unknown and that has no file, where
//! PHP's reflection would throw for a class that does not exist.
//!
//! Messages and paths are `String`s: the messages end up in the JSON
//! baseline, which only takes UTF-8.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/phpunit-bridge DeprecationErrorHandler/Deprecation.php

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::path::MAIN_SEPARATOR;
use std::sync::{LazyLock, PoisonError, RwLock};
use std::{env, error, fs};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::numeric::format_g;
use php2rs_compatibility_tools::value::serialize::{Classes, unserialize};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `Symfony\Component\ErrorHandler\DebugClassLoader::class`.
const DEBUG_CLASS_LOADER: &str = "Symfony\\Component\\ErrorHandler\\DebugClassLoader";
/// `Doctrine\Deprecations\Deprecation::class`.
const DOCTRINE_DEPRECATION: &str = "Doctrine\\Deprecations\\Deprecation";
/// `Symfony\Bridge\PhpUnit\Legacy\SymfonyTestsListenerFor::class`, the
/// prefix of the bridge's PHPUnit listeners.
const SYMFONY_TESTS_LISTENER_FOR: &str =
    "Symfony\\Bridge\\PhpUnit\\Legacy\\SymfonyTestsListenerFor";

/// The exceptions of the deprecation handler's classes, with upstream's
/// messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `\InvalidArgumentException`.
    InvalidArgument(String),
    /// `\LogicException`.
    Logic(String),
    /// `\RuntimeException`.
    Runtime(String),
    /// `\TypeError`: an argument of the wrong type, such as an array where
    /// PHP declares a string (without PHP's "called in" suffix, which
    /// names a PHP file).
    Type(String),
    /// The `E_WARNING` PHP emits where it returns no value (a baseline file
    /// that cannot be written); an error handler turns it into an
    /// `\ErrorException`.
    Warning(String),
}

impl Error {
    /// The PHP class of the exception.
    pub const fn class(&self) -> &'static str {
        match self {
            Self::InvalidArgument(_) => "InvalidArgumentException",
            Self::Logic(_) => "LogicException",
            Self::Runtime(_) => "RuntimeException",
            Self::Type(_) => "TypeError",
            Self::Warning(_) => "ErrorException",
        }
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        match self {
            Self::InvalidArgument(m)
            | Self::Logic(m)
            | Self::Runtime(m)
            | Self::Type(m)
            | Self::Warning(m) => m,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl error::Error for Error {}

/// An argument in a [`Frame`]'s `args`.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    /// An array (the trace shows it as `Array`).
    Array,
    /// An object of this class.
    Object(String),
    /// A PHPUnit `TestCase` or `TestSuite` object: its class and
    /// `getName()`.
    Test {
        class: String,
        name: String,
    },
}

impl Arg {
    /// `(string) $arg` for scalars; `None` for null (`isset()` is false),
    /// arrays and objects.
    fn to_php_string(&self) -> Option<String> {
        match self {
            Self::Bool(b) => Some(if *b { "1" } else { "" }.to_owned()),
            Self::Int(i) => Some(i.to_string()),
            Self::Float(f) => Some(php2rs_compatibility_tools::value::numeric::float_to_string(
                *f,
            )),
            Self::String(s) => Some(s.clone()),
            Self::Null | Self::Array | Self::Object(_) | Self::Test { .. } => None,
        }
    }
}

/// A frame of a PHP backtrace (`debug_backtrace()`): each field is the
/// array key of the same name, `None` where the key is not set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frame {
    pub file: Option<String>,
    pub line: Option<i64>,
    pub function: Option<String>,
    pub class: Option<String>,
    /// The class of the frame's `object` (`get_class($frame['object'])`).
    pub object: Option<String>,
    /// The `type` key: `->` or `::`.
    pub call_type: Option<String>,
    pub args: Option<Vec<Arg>>,
}

impl Frame {
    /// An empty frame (`[]`).
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn file(mut self, file: &str) -> Self {
        self.file = Some(file.to_owned());
        self
    }

    #[must_use]
    pub const fn line(mut self, line: i64) -> Self {
        self.line = Some(line);
        self
    }

    #[must_use]
    pub fn function(mut self, function: &str) -> Self {
        self.function = Some(function.to_owned());
        self
    }

    #[must_use]
    pub fn class(mut self, class: &str) -> Self {
        self.class = Some(class.to_owned());
        self
    }

    /// Sets `object` to an object of class `class`.
    #[must_use]
    pub fn object(mut self, class: &str) -> Self {
        self.object = Some(class.to_owned());
        self
    }

    #[must_use]
    pub fn call_type(mut self, call_type: &str) -> Self {
        self.call_type = Some(call_type.to_owned());
        self
    }

    #[must_use]
    pub fn args(mut self, args: Vec<Arg>) -> Self {
        self.args = Some(args);
        self
    }

    /// `$frame['args'][$n]` when it is set (not null).
    fn arg(&self, n: usize) -> Option<&Arg> {
        self.args
            .as_ref()
            .and_then(|args| args.get(n))
            .filter(|arg| **arg != Arg::Null)
    }
}

/// `Deprecation::TYPE_*`: whose code triggered the deprecation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeprecationType {
    /// `type_self`: the project's own code.
    Self_,
    /// `type_direct`: the project calls a dependency that triggers it.
    Direct,
    /// `type_indirect`: a dependency calls another dependency.
    Indirect,
    /// `type_undetermined`.
    Undetermined,
}

impl DeprecationType {
    /// The PHP constant's value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Self_ => "type_self",
            Self::Direct => "type_direct",
            Self::Indirect => "type_indirect",
            Self::Undetermined => "type_undetermined",
        }
    }
}

/// `Deprecation::PATH_TYPE_*`: where a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathType {
    /// `path_type_vendor`: in a vendor directory.
    Vendor,
    /// `path_type_internal`: in the project's source directories.
    Self_,
    /// `path_type_undetermined`.
    Undetermined,
}

impl PathType {
    /// The PHP constant's value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vendor => "path_type_vendor",
            Self::Self_ => "path_type_internal",
            Self::Undetermined => "path_type_undetermined",
        }
    }
}

/// What PHP learns from Composer's autoloaders and from reflection.
#[derive(Debug, Default)]
struct Environment {
    /// `Deprecation::$vendors`.
    vendors: Vec<String>,
    /// The autoloaders' source directories (`realpath()`ed), from which
    /// PHP derives `Deprecation::$internalPaths`.
    source_paths: Vec<String>,
    /// `ReflectionClass::getFileName()`, by lower-case class name.
    class_files: HashMap<String, String>,
    /// PHPUnit's groups of a test method, by lower-case class and method.
    groups: HashMap<(String, String), Vec<String>>,
}

static ENVIRONMENT: LazyLock<RwLock<Environment>> =
    LazyLock::new(|| RwLock::new(Environment::default()));

fn class_key(class: &str) -> String {
    class.trim_start_matches('\\').to_ascii_lowercase()
}

/// Stands in for one Composer autoloader (a `ComposerAutoloaderInit*`
/// class): `vendor_dir` becomes a vendor directory and the existing
/// `prefix_dirs` (the loader's PSR-0 and PSR-4 prefixes and fallback
/// directories) source directories, as PHP reads them. As in PHP, a
/// directory without `composer/installed.json` is not taken; returns
/// whether it was.
pub fn register_composer_autoloader(vendor_dir: &str, prefix_dirs: &[&str]) -> bool {
    let vendor_dir = realpath(vendor_dir).unwrap_or_else(|| vendor_dir.to_owned());
    if fs::metadata(format!("{vendor_dir}/composer/installed.json")).is_err() {
        return false;
    }
    let mut environment = ENVIRONMENT.write().unwrap_or_else(PoisonError::into_inner);
    environment.vendors.push(vendor_dir);
    environment
        .source_paths
        .extend(prefix_dirs.iter().filter_map(|prefix| realpath(prefix)));
    true
}

/// Adds a vendor directory that is not a Composer one: PHP adds the
/// bridge's `Legacy` directory and, once loaded, the directory of
/// `Symfony\Component\ErrorHandler\DebugClassLoader`.
pub fn register_vendor_dir(dir: &str) {
    ENVIRONMENT
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .vendors
        .push(dir.to_owned());
}

/// Records the file that declares `class`
/// (`ReflectionClass::getFileName()`).
pub fn register_class_file(class: &str, file: &str) {
    ENVIRONMENT
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .class_files
        .insert(class_key(class), file.to_owned());
}

/// Records the PHPUnit groups (`@group`, `#[Group]`) of the test method
/// `class::method`; a `legacy` group makes its deprecations legacy.
pub fn register_test_groups(class: &str, method: &str, groups: &[&str]) {
    ENVIRONMENT
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .groups
        .insert(
            (class_key(class), method.to_ascii_lowercase()),
            groups.iter().map(|&group| group.to_owned()).collect(),
        );
}

/// Forgets everything the `register_*` functions recorded.
pub fn reset_environment() {
    *ENVIRONMENT.write().unwrap_or_else(PoisonError::into_inner) = Environment::default();
}

/// `realpath($path)`: the canonical absolute path of an existing file,
/// `None` for `false`. As in PHP, `''` is the current directory.
fn realpath(path: &str) -> Option<String> {
    let resolved = if path.is_empty() {
        fs::canonicalize(env::current_dir().ok()?).ok()?
    } else {
        fs::canonicalize(path).ok()?
    };
    let resolved = resolved.into_os_string().into_string().ok()?;
    Some(without_verbatim_prefix(resolved))
}

/// Windows' canonical paths start with `\\?\`, which PHP's do not.
#[cfg(windows)]
fn without_verbatim_prefix(path: String) -> String {
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(local) = path.strip_prefix(r"\\?\") {
        local.to_owned()
    } else {
        path
    }
}

#[cfg(not(windows))]
const fn without_verbatim_prefix(path: String) -> String {
    path
}

/// `(new \ReflectionClass($class))->getFileName()`, `''` for `false` (a
/// class without a recorded file).
fn class_file_name(class: &str) -> String {
    ENVIRONMENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .class_files
        .get(&class_key(class))
        .cloned()
        .unwrap_or_default()
}

/// The class a debug class loader message names: `"Class" that is
/// deprecated` or `should implement method "Class::method"`. PHP's
/// pattern is
/// `/(?|"([^"]++)" that is deprecated|should implement method "(?:static )?([^:]++))/`;
/// without the branch reset the class is in group 1 or 2, and the
/// possessive quantifiers match as the greedy ones do here.
static DEPRECATED_CLASS: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(br#"/"([^"]+)" that is deprecated|should implement method "(?:static )?([^:]+)/"#)
        .ok()
});
/// `/^(?:The|Method) "([^":]++)/`.
static NAMED_CLASS: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br#"/^(?:The|Method) "([^":]+)/"#).ok());

/// The first set group among `groups` of the first match of `pattern`.
fn first_group(
    pattern: &LazyLock<Option<Pcre>>,
    subject: &str,
    groups: &[usize],
) -> Option<String> {
    let pcre = pattern.as_ref()?;
    let found = pcre.captures_from(subject.as_bytes(), 0).ok()??;
    groups.iter().find_map(|&group| {
        let (start, end) = (*found.get(group)?)?;
        subject.get(start..end).map(str::to_owned)
    })
}

/// The class a debug class loader's message is about, if any.
fn class_from_message(message: &str) -> Option<String> {
    first_group(&DEPRECATED_CLASS, message, &[1, 2]).or_else(|| {
        if message.contains("()\" will return")
            || message.contains("native return type declaration")
        {
            None
        } else {
            first_group(&NAMED_CLASS, message, &[1])
        }
    })
}

/// `getOriginalFilesStack()` computed from a trace: the files of frames
/// that call a function, `require`/`include` statements excluded.
fn files_stack_of(trace: &[Frame]) -> Vec<String> {
    trace
        .iter()
        .filter_map(|frame| {
            let (file, function) = (frame.file.as_ref()?, frame.function.as_deref()?);
            if frame.class.is_none()
                && matches!(
                    function,
                    "require" | "require_once" | "include" | "include_once"
                )
            {
                return None;
            }
            Some(file.clone())
        })
        .collect()
}

/// `lineShouldBeSkipped()`: frames without a class, of reflection or of
/// PHPUnit.
fn line_should_be_skipped(line: &Frame) -> bool {
    line.class
        .as_deref()
        .is_none_or(|class| class == "ReflectionMethod" || class.starts_with("PHPUnit\\"))
}

/// A value of the unserialized report as a string (`null` is `None`).
fn report_string(report: &PhpArray, key: &str) -> Option<String> {
    match report.get(&Key::from_bytes(key.as_bytes()))? {
        Value::Null => None,
        value => Some(
            value
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        ),
    }
}

/// One deprecation.
#[derive(Debug, Clone, PartialEq)]
pub struct Deprecation {
    trace: Vec<Frame>,
    message: String,
    /// $languageDeprecation: a deprecation of the PHP language itself.
    from_language: bool,
    origin_class: Option<String>,
    origin_method: Option<String>,
    triggering_file: String,
    triggering_class: Option<String>,
    /// Set when the constructor computes it; else derived from `trace`.
    original_files_stack: Option<Vec<String>>,
}

impl Deprecation {
    pub const PATH_TYPE_VENDOR: PathType = PathType::Vendor;
    pub const PATH_TYPE_SELF: PathType = PathType::Self_;
    pub const PATH_TYPE_UNDETERMINED: PathType = PathType::Undetermined;

    pub const TYPE_SELF: DeprecationType = DeprecationType::Self_;
    pub const TYPE_DIRECT: DeprecationType = DeprecationType::Direct;
    pub const TYPE_INDIRECT: DeprecationType = DeprecationType::Indirect;
    pub const TYPE_UNDETERMINED: DeprecationType = DeprecationType::Undetermined;

    /// `new Deprecation($message, $trace, $file, $languageDeprecation)`.
    pub fn new(
        message: &str,
        mut trace: Vec<Frame>,
        file: &str,
        language_deprecation: bool,
    ) -> Self {
        let mut file = file.to_owned();
        let mut triggering_class = None;
        if let Some(frame) = trace.get(2) {
            if frame.class.as_deref() == Some(DEBUG_CLASS_LOADER) {
                triggering_class = frame.arg(0).and_then(Arg::to_php_string);
            }
            match frame.function.as_deref() {
                Some("trigger_deprecation") => {
                    file = frame.file.clone().unwrap_or_default();
                    trace.remove(1);
                }
                Some("delegateTriggerToBackend")
                    if frame.class.as_deref() == Some(DOCTRINE_DEPRECATION) =>
                {
                    file = trace
                        .get(3)
                        .and_then(|frame| frame.file.clone())
                        .unwrap_or_default();
                    trace.drain(1..3);
                }
                _ => {}
            }
        }

        let mut this = Self {
            trace,
            message: message.to_owned(),
            from_language: language_deprecation,
            origin_class: None,
            origin_method: None,
            triggering_file: file,
            triggering_class,
            original_files_stack: None,
        };

        let mut i = this.trace.len();
        while 1 < i {
            i -= 1;
            if !line_should_be_skipped(&this.trace[i]) {
                break;
            }
        }
        let line = this.trace.get(i).cloned().unwrap_or_default();

        this.find_debug_class_loader(i);

        if line.object.is_none() && line.class.is_none() {
            return this;
        }

        if this.read_serialized_report() {
            return this;
        }

        let before = i.checked_sub(2).and_then(|k| this.trace.get(k));
        let listener_class = line
            .class
            .as_deref()
            .filter(|class| class.starts_with(SYMFONY_TESTS_LISTENER_FOR));
        let (Some(_), Some(before_function)) = (
            listener_class,
            before.and_then(|frame| frame.function.as_deref()),
        ) else {
            this.origin_class = line.object.or(line.class);
            this.origin_method = line.function;

            return this;
        };

        if let Some(Arg::Test { class, name }) = line.arg(0)
            && ("trigger_error" != before_function
                || before.is_some_and(|frame| frame.class.is_some()))
        {
            this.origin_class = Some(class.clone());
            this.origin_method = Some(name.clone());
        }

        this
    }

    /// The constructor's search, below the line `i`, for a deprecation the
    /// debug class loader triggered with `trigger_error()`: the triggering
    /// file is the class's file, or the file of the class its message
    /// names.
    fn find_debug_class_loader(&mut self, i: usize) {
        let trace = &self.trace;
        for j in 1..i {
            let (Some(function), Some(next)) = (trace[j].function.as_deref(), trace.get(1 + j))
            else {
                continue;
            };
            let (Some(next_class), Some(class)) = (next.class.as_deref(), next.arg(0)) else {
                continue;
            };
            if function == "trigger_error" && trace[j].class.is_none() {
                if next_class == DEBUG_CLASS_LOADER {
                    let class = class.to_php_string().unwrap_or_default();
                    self.triggering_file = match next.arg(1) {
                        Some(file) => {
                            realpath(&file.to_php_string().unwrap_or_default()).unwrap_or_default()
                        }
                        None => class_file_name(&class),
                    };
                    let mut stack = files_stack_of(trace);
                    stack.splice(0..j.min(stack.len()), [self.triggering_file.clone()]);
                    if let Some(class) = class_from_message(&self.message) {
                        self.triggering_file = class_file_name(&class);
                        stack.insert(0, self.triggering_file.clone());
                    }
                    self.original_files_stack = Some(stack);
                }
                break;
            }
        }
    }

    /// The constructor's reading of a message that is a PHPUnit listener's
    /// serialized report (`deprecation`, `class`, `method`, `files_stack`,
    /// `triggering_file`); false for any other message.
    fn read_serialized_report(&mut self) -> bool {
        let parsed = unserialize(
            self.message.as_bytes(),
            &Classes::new(),
            &Registry::default(),
        );
        let Some(Value::Array(report)) = parsed else {
            return false;
        };
        let Some(deprecation) = report_string(&report, "deprecation") else {
            return false;
        };
        self.message = deprecation;
        self.origin_class = report_string(&report, "class");
        self.origin_method = report_string(&report, "method");
        if let Some(Value::Array(files)) = report.get(&Key::from_bytes(b"files_stack")) {
            self.original_files_stack = Some(
                files
                    .values()
                    .map(|file| {
                        file.to_php_string()
                            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
                    })
                    .collect(),
            );
        }
        // If the deprecation has been triggered via
        // \Symfony\Bridge\PhpUnit\Legacy\SymfonyTestsListenerTrait::endTest()
        // then we need to use the serialized information to determine
        // if the error has been triggered from vendor code.
        if let Some(triggering_file) = report_string(&report, "triggering_file") {
            self.triggering_file = triggering_file;
        }

        true
    }

    /// `originatesFromDebugClassLoader()`.
    pub const fn originates_from_debug_class_loader(&self) -> bool {
        self.triggering_class.is_some()
    }

    /// `triggeringClass()`.
    pub fn triggering_class(&self) -> Result<&str, Error> {
        self.triggering_class.as_deref().ok_or_else(|| {
            Error::Logic(
                "Check with originatesFromDebugClassLoader() before calling this method.".into(),
            )
        })
    }

    /// `originatesFromAnObject()`.
    pub const fn originates_from_an_object(&self) -> bool {
        self.origin_class.is_some()
    }

    /// `originatingClass()`: an anonymous class is named after its parent,
    /// else its first interface, else `class`.
    pub fn originating_class(&self) -> Result<String, Error> {
        let Some(class) = self.origin_class.as_deref() else {
            return Err(Error::Logic(
                "Check with originatesFromAnObject() before calling this method.".into(),
            ));
        };

        let Some(at) = class.find("@anonymous\0") else {
            return Ok(class.to_owned());
        };
        // PHP names an anonymous class after its parent or first
        // interface: that name stands in for a class nobody declared
        let base = match symfony_php_classes::class_info(class) {
            Some(info) => info
                .parents
                .first()
                .or_else(|| info.interfaces.first())
                .map_or_else(|| "class".to_owned(), Clone::clone),
            None => class[..at].to_owned(),
        };

        Ok(format!("{base}@anonymous"))
    }

    /// `originatingMethod()`.
    pub fn originating_method(&self) -> Result<&str, Error> {
        self.origin_method.as_deref().ok_or_else(|| {
            Error::Logic("Check with originatesFromAnObject() before calling this method.".into())
        })
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &str {
        &self.message
    }

    /// `isLegacy()`: triggered by a legacy test (`testLegacy*`,
    /// `provideLegacy*`, `getLegacy*`, a `\Legacy` class or the `legacy`
    /// group).
    pub fn is_legacy(&self) -> Result<bool, Error> {
        let Some(class) = self
            .origin_class
            .as_deref()
            .filter(|class| !class.is_empty() && *class != "0")
        else {
            return Ok(false);
        };
        let info = symfony_php_classes::class_info(class);
        if info.as_ref().is_some_and(|info| info.internal) {
            return Ok(false);
        }

        let method = self.originating_method()?;

        if method.starts_with("testLegacy")
            || method.starts_with("provideLegacy")
            || method.starts_with("getLegacy")
            || class.find("\\Legacy").is_some_and(|at| at > 0)
        {
            return Ok(true);
        }

        // The method can be inherited from an internal class, in which case it has no
        // doc block nor any file/line to read annotations or attributes from.
        if let Some(info) = &info {
            let Some(declared) = info.get_method(method) else {
                return Ok(false);
            };
            let internal =
                if declared.class.is_empty() || declared.class.eq_ignore_ascii_case(&info.name) {
                    info.internal
                } else {
                    symfony_php_classes::class_info(&declared.class).is_some_and(|c| c.internal)
                };
            if internal {
                return Ok(false);
            }
        }

        let environment = ENVIRONMENT.read().unwrap_or_else(PoisonError::into_inner);
        Ok(environment
            .groups
            .get(&(class_key(class), method.to_ascii_lowercase()))
            .is_some_and(|groups| groups.iter().any(|group| group == "legacy")))
    }

    /// `isMuted()`: `ReflectionType::__toString()`'s deprecation when
    /// PHPUnit calls it.
    pub fn is_muted(&self) -> bool {
        if "Function ReflectionType::__toString() is deprecated" != self.message {
            return false;
        }
        if let Some(class) = self.trace.get(1).and_then(|frame| frame.class.as_deref()) {
            return class.starts_with("PHPUnit\\");
        }

        self.triggering_file.contains(&format!(
            "{MAIN_SEPARATOR}vendor{MAIN_SEPARATOR}phpunit{MAIN_SEPARATOR}"
        ))
    }

    /// `getType()`: tells whether both the calling package and the called
    /// package are vendor packages.
    pub fn get_type(&self) -> DeprecationType {
        let environment = ENVIRONMENT.read().unwrap_or_else(PoisonError::into_inner);
        let path_type = environment.path_type(&self.triggering_file);
        if self.from_language && PathType::Vendor == path_type {
            // the triggering file must be used for language deprecations
            return DeprecationType::Indirect;
        }
        if PathType::Self_ == path_type {
            return DeprecationType::Self_;
        }
        if PathType::Undetermined == path_type {
            return DeprecationType::Undetermined;
        }
        let mut erroring_package: Option<String> = None;

        for file in self.original_files_stack().iter() {
            if "-" == file || "Standard input code" == file || realpath(file).is_none() {
                continue;
            }
            match environment.path_type(file) {
                PathType::Self_ => return DeprecationType::Direct,
                PathType::Undetermined => return DeprecationType::Undetermined,
                PathType::Vendor => {}
            }
            if let Some(erroring_package) = &erroring_package {
                let package = environment.package(file);
                if package.as_deref() != Some("composer")
                    && package.as_ref() != Some(erroring_package)
                {
                    return DeprecationType::Indirect;
                }
                continue;
            }
            // a vendor path always has a vendor directory: the file
            // stands in for the package PHP would always find
            erroring_package = Some(environment.package(file).unwrap_or_else(|| file.clone()));
        }

        DeprecationType::Direct
    }

    /// `getOriginalFilesStack()`.
    fn original_files_stack(&self) -> Cow<'_, [String]> {
        match &self.original_files_stack {
            Some(stack) => Cow::Borrowed(stack),
            None => Cow::Owned(files_stack_of(&self.trace)),
        }
    }

    /// PHP's `Exception::getTraceAsString()` of the trace.
    fn trace_as_string(&self) -> String {
        let mut out = String::new();
        for (n, frame) in self.trace.iter().enumerate() {
            let _ = write!(out, "#{n} ");
            match &frame.file {
                Some(file) => {
                    let _ = write!(out, "{file}({}): ", frame.line.unwrap_or(0));
                }
                None => out.push_str("[internal function]: "),
            }
            if let Some(class) = &frame.class {
                out.push_str(class);
                out.push_str(frame.call_type.as_deref().unwrap_or_default());
            }
            out.push_str(frame.function.as_deref().unwrap_or_default());
            out.push('(');
            let args = frame.args.as_deref().unwrap_or_default();
            for (k, arg) in args.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                trace_arg(&mut out, arg);
            }
            out.push_str(")\n");
        }
        let _ = write!(out, "#{} {{main}}", self.trace.len());
        out
    }
}

/// An argument as `getTraceAsString()` shows it.
fn trace_arg(out: &mut String, arg: &Arg) {
    match arg {
        Arg::Null => out.push_str("NULL"),
        Arg::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Arg::Int(i) => {
            let _ = write!(out, "{i}");
        }
        Arg::Float(f) => {
            let text = format_g(*f, Some(14), true);
            out.push_str(&text);
            if text.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
                out.push_str(".0");
            }
        }
        Arg::String(s) => {
            // zend.exception_string_param_max_len: 15 bytes
            out.push('\'');
            if s.len() > 15 {
                out.push_str(&String::from_utf8_lossy(&s.as_bytes()[..15]));
                out.push_str("...");
            } else {
                out.push_str(s);
            }
            out.push('\'');
        }
        Arg::Array => out.push_str("Array"),
        Arg::Object(class) | Arg::Test { class, .. } => {
            let _ = write!(out, "Object({class})");
        }
    }
}

impl Environment {
    /// `getPathType()`.
    fn path_type(&self, path: &str) -> PathType {
        let real_path = realpath(path);
        if real_path.is_none() && "-" != path && "Standard input code" != path {
            return PathType::Undetermined;
        }
        let real_path = real_path.unwrap_or_default();
        for vendor in &self.vendors {
            if real_path.starts_with(vendor.as_str())
                && matches!(real_path.as_bytes().get(vendor.len()), Some(&c) if c == b'/' || c == MAIN_SEPARATOR as u8)
            {
                return PathType::Vendor;
            }
        }

        if self
            .internal_paths()
            .any(|internal| real_path.starts_with(internal))
        {
            return PathType::Self_;
        }

        PathType::Undetermined
    }

    /// `Deprecation::$internalPaths`: each source directory once per vendor
    /// directory it is not in, as PHP builds it.
    fn internal_paths(&self) -> impl Iterator<Item = &str> {
        self.source_paths.iter().flat_map(move |path| {
            self.vendors
                .iter()
                .filter(move |vendor| !path.starts_with(vendor.as_str()))
                .map(move |_| path.as_str())
        })
    }

    /// `getPackage()`: `vendor/package` of a file in a vendor directory;
    /// `None` where PHP throws `No vendors found for path "%s".` (never
    /// after `getPathType()` found the file in a vendor directory).
    fn package(&self, path: &str) -> Option<String> {
        let path = realpath(path).unwrap_or_else(|| path.to_owned());
        let vendor_root = self
            .vendors
            .iter()
            .find(|vendor| path.starts_with(vendor.as_str()))?;
        let relative_path = path.get(vendor_root.len() + 1..).unwrap_or_default();
        let Some(at) = relative_path.find(MAIN_SEPARATOR) else {
            return Some("symfony".to_owned());
        };
        let vendor = &relative_path[..at];
        let rest = relative_path.get(at + 1..).unwrap_or_default();
        let package = rest.find(MAIN_SEPARATOR).map_or("", |end| &rest[..end]);

        Some(
            format!("{vendor}/{package}")
                .trim_end_matches('/')
                .to_owned(),
        )
    }
}

impl fmt::Display for Deprecation {
    /// `toString()`: the message, where it comes from and its stack trace.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.originates_from_an_object() {
            writeln!(
                f,
                "deprecation triggered by {}::{}:",
                self.originating_class().unwrap_or_default(),
                self.originating_method().unwrap_or_default()
            )?;
        }
        let cwd = env::current_dir()
            .ok()
            .and_then(|cwd| cwd.into_os_string().into_string().ok())
            .unwrap_or_default();
        let trace = self
            .trace_as_string()
            .replace(&format!(" {cwd}{MAIN_SEPARATOR}"), " ");

        write!(f, "{}\nStack trace:\n{trace}\n", self.message)
    }
}
