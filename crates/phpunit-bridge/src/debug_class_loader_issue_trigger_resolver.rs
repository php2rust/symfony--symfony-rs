//! `DebugClassLoaderIssueTriggerResolver`: resolves the semantic caller
//! and callee of deprecations triggered by `DebugClassLoader`.
//!
//! PHPUnit 13.1 gives upstream's resolver the frames of
//! `debug_backtrace()`. Rust has no such frames:
//! [`trace`](DebugClassLoaderIssueTriggerResolver::trace) makes them, in an
//! error handler, from the classes that `DebugClassLoader` checks at that
//! time. The classes are the ones of `symfony_error_handler::engine`.
//!
//! Upstream: symfony/phpunit-bridge DebugClassLoaderIssueTriggerResolver.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::Value;
use symfony_error_handler::debug_class_loader::DebugClassLoader;
use symfony_error_handler::engine::{self, ClassEntry, E_USER_DEPRECATED};

/// `DebugClassLoader::class`.
const DEBUG_CLASS_LOADER: &str = "Symfony\\Component\\ErrorHandler\\DebugClassLoader";

/// A frame of `debug_backtrace()`, as far as the resolver reads it.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// `$frame['class']`.
    pub class: Option<String>,
    /// `$frame['function']`.
    pub function: String,
    /// `$frame['args']`.
    pub args: Vec<Value>,
}

/// `PHPUnit\Runner\IssueTriggerResolver\Resolution`: the files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// `callee()`.
    pub callee: String,
    /// `caller()`.
    pub caller: String,
}

/// `DebugClassLoaderIssueTriggerResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DebugClassLoaderIssueTriggerResolver;

impl DebugClassLoaderIssueTriggerResolver {
    /// The trace of a deprecation, for an error handler that is called
    /// while `DebugClassLoader` checks a class: `trigger_error()`, then the
    /// checks in progress, the innermost first. Empty when none is.
    pub fn trace(message: &str) -> Vec<Frame> {
        let checks = DebugClassLoader::checks_in_progress();
        if checks.is_empty() {
            return Vec::new();
        }

        let trigger = Frame {
            class: None,
            function: "trigger_error".to_owned(),
            args: vec![Value::from(message), Value::Int(E_USER_DEPRECATED)],
        };
        let checks = checks.into_iter().map(|(class, file)| Frame {
            class: Some(DEBUG_CLASS_LOADER.to_owned()),
            function: "checkClass".to_owned(),
            args: std::iter::once(class)
                .chain(file)
                .map(Value::from)
                .collect(),
        });
        std::iter::once(trigger).chain(checks).collect()
    }

    /// `resolve($trace, $message)`.
    pub fn resolve(trace: &[Frame], message: &str) -> Option<Resolution> {
        let (caller_class, caller_file) = caller(trace, message)?;
        let loaded = engine::class(&caller_class)?;
        let callee = match callee_class(message) {
            Some(class) => engine::class(&class)?,
            None => loaded.clone(),
        };

        let caller_file = caller_file.or_else(|| file_name(&loaded))?;

        // PHP-internal classes and interfaces have no file name. Use the
        // loaded class instead: it is the implementation that must be
        // adjusted.
        Some(Resolution {
            callee: file_name(&callee).unwrap_or_else(|| caller_file.clone()),
            caller: caller_file,
        })
    }
}

/// `(new \ReflectionClass($class))->getFileName()`.
fn file_name(class: &ClassEntry) -> Option<String> {
    class.file.clone().filter(|file| !file.is_empty())
}

fn string(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(text)) => Some(String::from_utf8_lossy(text.as_bytes()).into_owned()),
        _ => None,
    }
}

/// `caller($trace, $message)`: the loaded class and its file.
fn caller(trace: &[Frame], message: &str) -> Option<(String, Option<String>)> {
    let check = trace.windows(2).find_map(|frames| {
        let [trigger, check] = frames else {
            return None;
        };
        let is_check =
            check.class.as_deref() == Some(DEBUG_CLASS_LOADER) && check.function == "checkClass";
        let is_trigger = trigger.class.is_none()
            && trigger.function == "trigger_error"
            && string(trigger.args.first()).as_deref() == Some(message)
            && matches!(trigger.args.get(1), Some(Value::Int(level)) if *level == E_USER_DEPRECATED);
        (is_check && is_trigger).then_some(check)
    })?;

    let class = string(check.args.first())?;
    let file = string(check.args.get(1))
        .filter(|file| !file.is_empty())
        .and_then(|file| real_path(&file));

    Some((class, file))
}

/// `realpath($file) ?: null`.
fn real_path(file: &str) -> Option<String> {
    let real = php2rs_compatibility_tools::value::path::realpath(file.as_bytes())?;
    Some(String::from_utf8_lossy(&real).into_owned())
}

/// `calleeClass($message)`.
fn callee_class(message: &str) -> Option<String> {
    static PATTERNS: LazyLock<Vec<Pcre>> = LazyLock::new(|| {
        [
            r#"/^The "[^"]++" (?:class|interface|trait) (?:extends|implements|uses) "([^"]++)" that is deprecated/"#,
            r#"/^Class "[^"]++" should implement method "(?:static )?([^:]++)::/"#,
            r#"/^(?:The|Method) "([^":]++)/"#,
        ]
        .iter()
        .filter_map(|pattern| Pcre::new(pattern.as_bytes()).ok())
        .collect()
    });

    PATTERNS.iter().find_map(|pattern| {
        let groups = pattern
            .captures_from(message.as_bytes(), 0)
            .ok()
            .flatten()?;
        let (start, end) = groups.into_iter().nth(1).flatten()?;
        message.get(start..end).map(str::to_owned)
    })
}
