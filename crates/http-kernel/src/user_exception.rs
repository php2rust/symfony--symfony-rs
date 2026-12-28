//! Exception classes an application declares: a class with its parent,
//! its interfaces and its attributes (`#[WithHttpStatus]`,
//! `#[WithLogLevel]`), as reflection reports them, and a throwable of
//! such a class ([`UserException`]). `instanceof` and `$e::class` see
//! them through [`crate::exception::ancestry`].
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpString;

use crate::attribute::{WithHttpStatus, WithLogLevel};
use crate::exception::{PhpClass, Throwable};

/// An attribute on an exception class or interface.
#[derive(Debug, Clone, PartialEq)]
pub enum ExceptionAttribute {
    WithHttpStatus(WithHttpStatus),
    WithLogLevel(WithLogLevel),
}

/// An interface an exception class implements.
#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionInterface {
    pub name: &'static str,
    /// The interfaces it extends.
    pub parents: Vec<Arc<Self>>,
    pub attributes: Vec<ExceptionAttribute>,
}

impl ExceptionInterface {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            parents: Vec::new(),
            attributes: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_attribute(mut self, attribute: ExceptionAttribute) -> Self {
        self.attributes.push(attribute);
        self
    }

    /// The interface and those it extends.
    fn names(&self, out: &mut Vec<&'static str>) {
        if !out.contains(&self.name) {
            out.push(self.name);
        }
        for parent in &self.parents {
            parent.names(out);
        }
    }
}

/// What an exception class extends.
#[derive(Debug, Clone, PartialEq)]
pub enum ParentClass {
    /// A PHP built-in exception class (`\Exception`, `\RuntimeException`, ...).
    Builtin(PhpClass),
    /// A declared class.
    Class(Arc<ExceptionClass>),
}

/// An exception class an application declares.
#[derive(Debug, Clone, PartialEq)]
pub struct ExceptionClass {
    pub name: &'static str,
    pub parent: ParentClass,
    /// The interfaces it implements itself.
    pub interfaces: Vec<Arc<ExceptionInterface>>,
    pub attributes: Vec<ExceptionAttribute>,
}

impl ExceptionClass {
    /// `class $name extends \Exception`.
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            parent: ParentClass::Builtin(PhpClass::Exception),
            interfaces: Vec::new(),
            attributes: Vec::new(),
        }
    }

    #[must_use]
    pub fn extends(mut self, parent: ParentClass) -> Self {
        self.parent = parent;
        self
    }

    #[must_use]
    pub fn implements(mut self, interface: Arc<ExceptionInterface>) -> Self {
        self.interfaces.push(interface);
        self
    }

    #[must_use]
    pub fn with_attribute(mut self, attribute: ExceptionAttribute) -> Self {
        self.attributes.push(attribute);
        self
    }

    /// The parent class, when it is a declared one.
    pub fn parent_class(&self) -> Option<&Arc<Self>> {
        match &self.parent {
            ParentClass::Class(parent) => Some(parent),
            ParentClass::Builtin(_) => None,
        }
    }

    /// `class_implements($class)` for the declared interfaces: its own,
    /// its parents', and those they extend.
    pub fn class_implements(&self) -> Vec<Arc<ExceptionInterface>> {
        fn add(interface: &Arc<ExceptionInterface>, out: &mut Vec<Arc<ExceptionInterface>>) {
            if !out.iter().any(|i| i.name == interface.name) {
                out.push(Arc::clone(interface));
            }
            for parent in &interface.parents {
                add(parent, out);
            }
        }
        let mut out: Vec<Arc<ExceptionInterface>> = Vec::new();
        let mut class = Some(self);
        while let Some(c) = class {
            for interface in &c.interfaces {
                add(interface, &mut out);
            }
            class = c.parent_class().map(AsRef::as_ref);
        }
        out
    }

    /// The class, its parents, then its interfaces: what `instanceof`
    /// accepts.
    pub fn ancestry(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let mut class = self;
        loop {
            out.push(class.name);
            match &class.parent {
                ParentClass::Class(parent) => class = parent,
                ParentClass::Builtin(builtin) => {
                    out.extend(builtin.ancestry());
                    break;
                }
            }
        }
        for interface in self.class_implements() {
            interface.names(&mut out);
        }
        out
    }
}

/// `new $class($message, $code, $previous)` for a declared class.
#[derive(Debug, Clone)]
pub struct UserException {
    pub(crate) class: Arc<ExceptionClass>,
    pub(crate) message: PhpString,
    pub(crate) code: i64,
    pub(crate) previous: Option<Throwable>,
    pub(crate) file: PhpString,
    pub(crate) line: i64,
}

impl UserException {
    pub fn new(class: Arc<ExceptionClass>, message: impl Into<PhpString>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
            file: PhpString::default(),
            line: 0,
        }
    }

    #[must_use]
    pub fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    #[must_use]
    pub fn with_previous(mut self, previous: Throwable) -> Self {
        self.previous = Some(previous);
        self
    }

    /// Where it was thrown (`getFile()`, `getLine()`).
    #[must_use]
    pub fn with_location(mut self, file: impl Into<PhpString>, line: i64) -> Self {
        self.file = file.into();
        self.line = line;
        self
    }

    /// As a shared throwable.
    pub fn throwable(self) -> Throwable {
        Arc::new(self)
    }

    pub fn class(&self) -> &Arc<ExceptionClass> {
        &self.class
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &PhpString {
        &self.message
    }

    /// `getCode()`.
    pub fn get_code(&self) -> i64 {
        self.code
    }

    /// `getPrevious()`.
    pub fn get_previous(&self) -> Option<&Throwable> {
        self.previous.as_ref()
    }
}

impl fmt::Display for UserException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message.to_string_lossy())
    }
}

impl std::error::Error for UserException {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.previous
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}
