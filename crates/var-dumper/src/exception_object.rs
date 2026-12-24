//! PHP's `\Exception`, `\Error` and `\ErrorException` objects, with the
//! file, line and trace PHP records when it creates one, for the casters
//! of `ExceptionCaster`.
//!
//! Rust errors have no PHP stack, so a program gives the place an
//! exception was created at ([`ExceptionObject::created_at`]) and its
//! trace frames (`['file' => ..., 'line' => ..., 'function' => ...,
//! 'class' => ..., 'type' => ..., 'args' => [...]]`, as
//! `getTrace()` gives them), as it registers class locations. The
//! object's properties are the ones `(array) $e` gives in PHP 8.4.27, in
//! its order.
//!
//! Upstream: none

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// Which of PHP's two base classes an object extends: they keep their
/// private properties (`string`, `trace`, `previous`) under their own
/// name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// `\Exception`.
    Exception,
    /// `\Error`.
    Error,
}

impl Base {
    const fn name(self) -> &'static str {
        match self {
            Self::Exception => "Exception",
            Self::Error => "Error",
        }
    }
}

/// `new \Exception($message)` (or `\Error`, `\ErrorException`, a
/// subclass): its properties and the trace PHP recorded.
#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionObject {
    /// The object's class.
    pub class: &'static str,
    pub base: Base,
    pub message: PhpString,
    pub code: i64,
    pub file: PhpString,
    pub line: i64,
    /// The frames of `getTrace()`, a list of arrays.
    pub trace: PhpArray,
    /// The previous throwable, or null.
    pub previous: Value,
    /// `ErrorException::$severity`; `None` for other classes.
    pub severity: Option<i64>,
}

impl ExceptionObject {
    fn new(class: &'static str, base: Base, message: &str) -> Self {
        Self {
            class,
            base,
            message: PhpString::from(message),
            code: 0,
            file: PhpString::default(),
            line: 0,
            trace: PhpArray::new(),
            previous: Value::Null,
            severity: None,
        }
    }

    /// `new \Exception($message)`.
    pub fn exception(message: &str) -> Self {
        Self::new("Exception", Base::Exception, message)
    }

    /// `new \Error($message)`.
    pub fn error(message: &str) -> Self {
        Self::new("Error", Base::Error, message)
    }

    /// `new \ErrorException($message)`: severity `E_ERROR`.
    pub fn error_exception(message: &str) -> Self {
        Self {
            severity: Some(1),
            ..Self::new("ErrorException", Base::Exception, message)
        }
    }

    /// The object as an instance of `class`, a subclass of its class.
    #[must_use]
    pub const fn of_class(mut self, class: &'static str) -> Self {
        self.class = class;
        self
    }

    /// Created at `file`:`line`, called through `trace`.
    #[must_use]
    pub fn created_at(mut self, file: &[u8], line: i64, trace: Vec<PhpArray>) -> Self {
        self.file = PhpString::from(file);
        self.line = line;
        self.trace = PhpArray::list(trace.into_iter().map(Value::Array));
        self
    }
}

impl php_value::PhpObject for ExceptionObject {
    fn class(&self) -> &'static str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        let protected = |name: &str| Key::from_bytes(format!("\0*\0{name}").as_bytes());
        let private =
            |name: &str| Key::from_bytes(format!("\0{}\0{name}", self.base.name()).as_bytes());
        let mut a = PhpArray::new();
        a.insert(protected("message"), Value::String(self.message.clone()));
        a.insert(private("string"), Value::from(""));
        a.insert(protected("code"), Value::Int(self.code));
        a.insert(protected("file"), Value::String(self.file.clone()));
        a.insert(protected("line"), Value::Int(self.line));
        a.insert(private("trace"), Value::Array(self.trace.clone()));
        a.insert(private("previous"), self.previous.clone());
        if let Some(severity) = self.severity {
            a.insert(protected("severity"), Value::Int(severity));
        }
        a
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class)
            || class.eq_ignore_ascii_case(self.base.name())
            || (self.severity.is_some() && class.eq_ignore_ascii_case("ErrorException"))
            || class.eq_ignore_ascii_case("Throwable")
            || class.eq_ignore_ascii_case("Stringable")
    }
}
