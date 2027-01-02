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

use std::sync::LazyLock;

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Visibility};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

/// `DOMException`, the one class of these that makes a property of its
/// parent (`$code`) public.
static DOM_EXCEPTION: LazyLock<ClassInfo> = LazyLock::new(|| {
    let declared = |class: &str, name: &str, visibility| {
        let mut property = PropertyInfo::new(name).visibility(visibility);
        class.clone_into(&mut property.class);
        property
    };
    let mut info = ClassInfo::new("DOMException");
    info.internal = true;
    info.parents = vec!["Exception".to_owned()];
    info.interfaces = vec!["Stringable".to_owned(), "Throwable".to_owned()];
    info.properties = vec![
        declared("DOMException", "code", Visibility::Public),
        declared("Exception", "message", Visibility::Protected),
        declared("Exception", "file", Visibility::Protected),
        declared("Exception", "line", Visibility::Protected),
    ];
    info.parent_private_properties = ["string", "trace", "previous"]
        .map(|name| declared("Exception", name, Visibility::Private))
        .to_vec();
    info
});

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

impl php2rs_compatibility_tools::value::PhpObject for ExceptionObject {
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
        // DOMException declares it again as a public property
        let has_public_code = self.class == "DOMException";
        if !has_public_code {
            a.insert(protected("code"), Value::Int(self.code));
        }
        a.insert(protected("file"), Value::String(self.file.clone()));
        a.insert(protected("line"), Value::Int(self.line));
        if has_public_code {
            a.insert("code", Value::Int(self.code));
        }
        a.insert(private("trace"), Value::Array(self.trace.clone()));
        a.insert(private("previous"), self.previous.clone());
        if let Some(severity) = self.severity {
            a.insert(protected("severity"), Value::Int(severity));
        }
        a
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        (self.class == DOM_EXCEPTION.name).then(|| &*DOM_EXCEPTION)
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
