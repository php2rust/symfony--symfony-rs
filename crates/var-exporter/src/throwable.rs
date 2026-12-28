//! PHP's exception and error classes as [`crate::deep_clone`] reads and
//! writes them: `Exception`, `Error` and the subclasses PHP declares. Their
//! properties are declared by `Exception` or `Error` (`message`, `code`,
//! `file`, `line` protected; `string`, `trace`, `previous` private, plus
//! `ErrorException`'s protected `severity`), which is the scope of each in
//! a payload. Reflection writes them whatever their visibility
//! ([`Throwable::set`]), as upstream's tests do with
//! `ReflectionProperty::setValue()`.
//!
//! Upstream: none

use std::sync::{Arc, PoisonError, RwLock};

use php2rs_compatibility_tools::value::value::{Object, Thrown, new_object};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};

use crate::deep_clone::{MutableClass, Property, State};
use crate::var_exporter::Error;

/// PHP's own throwable classes, with their parent class.
const CLASSES: &[(&str, &str)] = &[
    ("Exception", ""),
    ("Error", ""),
    ("ErrorException", "Exception"),
    ("TypeError", "Error"),
    ("ValueError", "Error"),
    ("ArithmeticError", "Error"),
    ("DivisionByZeroError", "ArithmeticError"),
    ("ArgumentCountError", "TypeError"),
    ("AssertionError", "Error"),
    ("UnhandledMatchError", "Error"),
    ("LogicException", "Exception"),
    ("BadFunctionCallException", "LogicException"),
    ("BadMethodCallException", "BadFunctionCallException"),
    ("DomainException", "LogicException"),
    ("InvalidArgumentException", "LogicException"),
    ("LengthException", "LogicException"),
    ("OutOfRangeException", "LogicException"),
    ("RuntimeException", "Exception"),
    ("OutOfBoundsException", "RuntimeException"),
    ("OverflowException", "RuntimeException"),
    ("RangeException", "RuntimeException"),
    ("UnderflowException", "RuntimeException"),
    ("UnexpectedValueException", "RuntimeException"),
];

/// The class names from `class` up to its root (`Exception` or `Error`).
fn lineage(class: &str) -> Option<Vec<&'static str>> {
    let mut found = Vec::new();
    let mut current = CLASSES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(class))?;
    loop {
        found.push(current.0);
        if current.1.is_empty() {
            return Some(found);
        }
        current = CLASSES.iter().find(|(name, _)| *name == current.1)?;
    }
}

/// The declared properties, with their default values.
fn defaults(root: &str, error_exception: bool) -> PhpArray {
    let mut properties = PhpArray::new();
    properties.insert("message", Value::from(""));
    properties.insert("string", Value::from(""));
    properties.insert("code", Value::Int(0));
    properties.insert("file", Value::from(""));
    properties.insert("line", Value::Int(0));
    properties.insert("trace", Value::Array(PhpArray::new()));
    properties.insert("previous", Value::Null);
    if error_exception && root == "Exception" {
        properties.insert("severity", Value::Int(1));
    }
    properties
}

/// An object of an exception or error class: its class, the classes it
/// extends, and its property values.
#[derive(Debug)]
pub struct Throwable {
    class: String,
    parents: Vec<String>,
    properties: RwLock<PhpArray>,
}

impl Throwable {
    /// An object of `class` made without its constructor; `parents` are
    /// its parent classes, ending with `Exception` or `Error`. `None` when
    /// they do not end so.
    pub fn without_constructor(class: &str, parents: &[&str]) -> Option<Self> {
        let root = *parents.last().unwrap_or(&class);
        if !matches!(root, "Exception" | "Error") {
            return None;
        }
        let error_exception = parents
            .iter()
            .chain([&class])
            .any(|c| c.eq_ignore_ascii_case("ErrorException"));
        Some(Self {
            class: class.to_owned(),
            parents: parents.iter().map(|&p| p.to_owned()).collect(),
            properties: RwLock::new(defaults(root, error_exception)),
        })
    }

    /// An object of one of PHP's own throwable classes.
    pub fn of(class: &str) -> Option<Self> {
        let lineage = lineage(class)?;
        let (own, parents) = lineage.split_first()?;
        Self::without_constructor(own, parents)
    }

    /// `new $class($message)`.
    pub fn new(class: &str, message: &str) -> Option<Self> {
        let throwable = Self::of(class)?;
        throwable.set("message", Value::from(message));
        Some(throwable)
    }

    /// The class that declares the properties: `Exception` or `Error`.
    pub fn root(&self) -> &str {
        self.parents.last().unwrap_or(&self.class)
    }

    /// The property `name`, whatever its visibility.
    pub fn get(&self, name: &str) -> Value {
        self.properties
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&Key::from(name))
            .cloned()
            .unwrap_or_default()
    }

    /// `(new ReflectionProperty($root, $name))->setValue($this, $value)`.
    pub fn set(&self, name: &str, value: Value) {
        self.set_key(Key::from(name), value);
    }

    fn set_key(&self, name: Key, value: Value) {
        self.properties
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name, value);
    }

    /// The hooks of [`crate::deep_clone`] for `class`, whose parents are
    /// `parents`.
    pub fn hooks(class: &str, parents: &[&str]) -> Option<MutableClass> {
        Self::without_constructor(class, parents)?;
        let own = class.to_owned();
        let parents: Vec<String> = parents.iter().map(|&p| p.to_owned()).collect();
        Some(MutableClass {
            describe: Arc::new(|object: &Object| {
                let throwable = object.downcast_ref::<Self>()?;
                let root = throwable.root().to_owned();
                let error_exception = throwable.instance_of("ErrorException");
                let defaults = defaults(&root, error_exception);
                let properties = throwable
                    .properties
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .iter()
                    // The trace is always kept: PHP fills it when the object
                    // is made, so the empty one is no default
                    .filter(|(name, value)| {
                        *name == &Key::from("trace")
                            || defaults
                                .get(name)
                                .is_none_or(|default| !default.identical(value))
                    })
                    .map(|(name, value)| {
                        let scope = if defaults.get(name).is_some() {
                            root.as_str()
                        } else {
                            "stdClass"
                        };
                        Property::new(scope, name.clone(), value.clone())
                    })
                    .collect();
                // Exception::__wakeup() and Error::__wakeup()
                Some(State::Properties {
                    properties,
                    wakeup: true,
                })
            }),
            instantiate: Arc::new(move || {
                let parents: Vec<&str> = parents.iter().map(String::as_str).collect();
                Self::without_constructor(&own, &parents)
                    .map(new_object)
                    .ok_or_else(|| Error(format!("Type \"{own}\" is not instantiable.")))
            }),
            hydrate: Arc::new(|object: &Object, _scope: &str, name: &Key, value: Value| {
                let throwable = object.downcast_ref::<Self>().ok_or_else(|| {
                    Error(format!("Type \"{}\" is not instantiable.", object.class()))
                })?;
                throwable.set_key(name.clone(), value);
                Ok(())
            }),
            wakeup: Some(Arc::new(|_: &Object| Ok(()))),
            unserialize: None,
        })
    }
}

/// The hooks of one of PHP's own throwable classes.
pub(crate) fn class_hooks(class: &str) -> Option<MutableClass> {
    let lineage = lineage(class)?;
    let (own, parents) = lineage.split_first()?;
    Throwable::hooks(own, parents)
}

impl PhpObject for Throwable {
    fn class(&self) -> &str {
        &self.class
    }

    /// `(array)`: protected names as `\0*\0name`, private ones as
    /// `\0<root>\0name`.
    fn properties(&self) -> PhpArray {
        let root = self.root().to_owned();
        let mut array = PhpArray::new();
        for (name, value) in self
            .properties
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            let bytes = name.bytes();
            let mangled = match &*bytes {
                b"string" | b"trace" | b"previous" => {
                    let mut m = format!("\0{root}\0").into_bytes();
                    m.extend_from_slice(&bytes);
                    m
                }
                b"message" | b"code" | b"file" | b"line" | b"severity" => {
                    let mut m = b"\0*\0".to_vec();
                    m.extend_from_slice(&bytes);
                    m
                }
                _ => bytes.to_vec(),
            };
            array.insert(Key::from_bytes(&mangled), value.clone());
        }
        array
    }

    fn property(&self, _name: &[u8]) -> Option<Value> {
        None
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case("Throwable")
            || class.eq_ignore_ascii_case("Stringable")
            || self.parents.iter().any(|p| p.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "getMessage",
            "getCode",
            "getFile",
            "getLine",
            "getTrace",
            "getPrevious",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let property = match name.to_ascii_lowercase().as_str() {
            "getmessage" => "message",
            "getcode" => "code",
            "getfile" => "file",
            "getline" => "line",
            "gettrace" => "trace",
            "getprevious" => "previous",
            "getseverity" if self.instance_of("ErrorException") => "severity",
            _ => return None,
        };
        Some(Ok(self.get(property)))
    }
}
