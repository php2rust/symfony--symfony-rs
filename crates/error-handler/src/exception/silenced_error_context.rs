//! Port of Symfony\Component\ErrorHandler\Exception\SilencedErrorContext.php:
//! a silenced error, as a PHP object (its properties are what the
//! var-dumper casts and the profiler stores).
//!
//! Upstream: symfony/error-handler Exception/SilencedErrorContext.php

use std::sync::LazyLock;
use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};

/// `Symfony\Component\ErrorHandler\Exception\SilencedErrorContext`.
pub const CLASS: &str = "Symfony\\Component\\ErrorHandler\\Exception\\SilencedErrorContext";

/// `new SilencedErrorContext($severity, $file, $line, $trace, $count)`.
#[derive(Debug)]
pub struct SilencedErrorContext {
    severity: i64,
    file: PhpString,
    line: i64,
    trace: PhpArray,
    /// `public int $count`.
    count: AtomicI64,
}

impl SilencedErrorContext {
    pub fn new(severity: i64, file: impl Into<PhpString>, line: i64) -> Self {
        Self {
            severity,
            file: file.into(),
            line,
            trace: PhpArray::new(),
            count: AtomicI64::new(1),
        }
    }

    /// With `$trace`.
    #[must_use]
    pub fn with_trace(mut self, trace: PhpArray) -> Self {
        self.trace = trace;
        self
    }

    /// With `$count`.
    #[must_use]
    pub fn with_count(self, count: i64) -> Self {
        self.count.store(count, Ordering::Relaxed);
        self
    }

    /// `getSeverity()`.
    pub const fn get_severity(&self) -> i64 {
        self.severity
    }

    /// `getFile()`.
    pub const fn get_file(&self) -> &PhpString {
        &self.file
    }

    /// `getLine()`.
    pub const fn get_line(&self) -> i64 {
        self.line
    }

    /// `getTrace()`.
    pub const fn get_trace(&self) -> &PhpArray {
        &self.trace
    }

    /// `$count`.
    pub fn count(&self) -> i64 {
        self.count.load(Ordering::Relaxed)
    }

    /// `$this->count = $count`.
    pub fn set_count(&self, count: i64) {
        self.count.store(count, Ordering::Relaxed);
    }

    /// `jsonSerialize()`.
    pub fn json_serialize(&self) -> PhpArray {
        let mut a = PhpArray::new();
        a.insert("severity", Value::Int(self.severity));
        a.insert("file", Value::String(self.file.clone()));
        a.insert("line", Value::Int(self.line));
        a.insert("trace", Value::Array(self.trace.clone()));
        a.insert("count", Value::Int(self.count()));
        a
    }
}

/// `public int $count = 1` and the promoted private properties.
static CLASS_INFO: LazyLock<ClassInfo> = LazyLock::new(|| {
    let private = |name: &str, ty: &str| {
        PropertyInfo::new(name)
            .typed(ty)
            .visibility(Visibility::Private)
    };
    ClassInfo::new(CLASS)
        .property(PropertyInfo::new("count").typed("int"))
        .property(private("severity", "int"))
        .property(private("file", "string"))
        .property(private("line", "int"))
        .property(private("trace", "array"))
});

impl PhpObject for SilencedErrorContext {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&CLASS_INFO)
    }

    /// `(array) $context`: `$count` is declared first, then the promoted
    /// private properties.
    fn properties(&self) -> PhpArray {
        let private = |name: &str| Key::from_bytes(format!("\0{CLASS}\0{name}").as_bytes());
        let mut a = PhpArray::new();
        a.insert("count", Value::Int(self.count()));
        a.insert(private("severity"), Value::Int(self.severity));
        a.insert(private("file"), Value::String(self.file.clone()));
        a.insert(private("line"), Value::Int(self.line));
        a.insert(private("trace"), Value::Array(self.trace.clone()));
        a
    }

    fn instance_of(&self, class: &str) -> bool {
        class == CLASS || class == "JsonSerializable"
    }

    fn json_serialize(&self) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(Value::Array(self.json_serialize())))
    }

    fn methods(&self) -> Vec<String> {
        [
            "getSeverity",
            "getFile",
            "getLine",
            "getTrace",
            "jsonSerialize",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        let value = match name {
            "getSeverity" => Value::Int(self.severity),
            "getFile" => Value::String(self.file.clone()),
            "getLine" => Value::Int(self.line),
            "getTrace" => Value::Array(self.trace.clone()),
            "jsonSerialize" => Value::Array(self.json_serialize()),
            _ => return None,
        };
        Some(Ok(value))
    }
}

/// What a logger shows of the context it gets as `exception` (it is not
/// a throwable in PHP, but the error handler logs it in that place).
impl std::fmt::Display for SilencedErrorContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{CLASS} in {}:{}",
            String::from_utf8_lossy(self.file.as_bytes()),
            self.line
        )
    }
}

impl std::error::Error for SilencedErrorContext {}
