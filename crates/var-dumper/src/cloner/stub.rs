//! Port of Symfony\Component\VarDumper\Cloner\Stub.php: the main
//! properties of a cloned value (an object, a resource, a long string, an
//! array, a reference).
//!
//! A PHP `Stub` is an object, and casters put stubs (a `CutStub`, a
//! `ClassStub`, ...) in the arrays they return. Here [`StubObject`] is that
//! object: a [`Stub`] behind a lock, with the subclass it is ([`Kind`]).
//! Copies of the value reach the same stub, as PHP object handles do.
//!
//! `__serialize()` is not ported (nothing serializes a stub here).
//!
//! Upstream: symfony/var-dumper Cloner/Stub.php

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php_value::{Object, PhpArray, PhpObject, PhpString, Value};

/// The properties of a `Stub`.
#[derive(Debug, Clone, PartialEq)]
pub struct Stub {
    /// One of the `TYPE_*` constants.
    pub r#type: i64,
    /// The class of an object, the type of a resource, `STRING_*` for a
    /// string, `ARRAY_*` for an array (`string|int|null`).
    pub class: Value,
    pub value: Value,
    pub cut: i64,
    pub handle: i64,
    pub ref_count: i64,
    pub position: i64,
    pub attr: PhpArray,
}

impl Stub {
    pub const TYPE_REF: i64 = 1;
    pub const TYPE_STRING: i64 = 2;
    pub const TYPE_ARRAY: i64 = 3;
    pub const TYPE_OBJECT: i64 = 4;
    pub const TYPE_RESOURCE: i64 = 5;
    pub const TYPE_SCALAR: i64 = 6;

    pub const STRING_BINARY: i64 = 1;
    pub const STRING_UTF8: i64 = 2;

    pub const ARRAY_ASSOC: i64 = 1;
    pub const ARRAY_INDEXED: i64 = 2;

    /// `new Stub()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The class as a string (`(string) $stub->class`).
    pub fn class_str(&self) -> String {
        match &self.class {
            Value::String(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
            Value::Int(i) => i.to_string(),
            _ => String::new(),
        }
    }

    /// The public properties, in declaration order (`(array) $stub`).
    pub fn to_array(&self) -> PhpArray {
        let mut a = PhpArray::new();
        a.insert("type", Value::Int(self.r#type));
        a.insert("class", self.class.clone());
        a.insert("value", self.value.clone());
        a.insert("cut", Value::Int(self.cut));
        a.insert("handle", Value::Int(self.handle));
        a.insert("refCount", Value::Int(self.ref_count));
        a.insert("position", Value::Int(self.position));
        a.insert("attr", Value::Array(self.attr.clone()));
        a
    }
}

impl Default for Stub {
    fn default() -> Self {
        Self {
            r#type: Self::TYPE_REF,
            class: Value::String(PhpString::default()),
            value: Value::Null,
            cut: 0,
            handle: 0,
            ref_count: 0,
            position: 0,
            attr: PhpArray::new(),
        }
    }
}

/// The class of a stub object: `Stub` or one of the casters' subclasses,
/// with the properties a subclass adds.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Stub,
    CutStub,
    /// `CutArrayStub::$preservedSubset`.
    CutArrayStub(PhpArray),
    ConstStub,
    ClassStub,
    /// `LinkStub::$inVendor`.
    LinkStub(bool),
    /// `EnumStub::$dumpKeys`.
    EnumStub(bool),
    ScalarStub,
    UninitializedStub,
    VirtualStub,
}

impl Kind {
    /// The class name, as `get_class()` gives it.
    pub const fn class(&self) -> &'static str {
        match self {
            Self::Stub => "Symfony\\Component\\VarDumper\\Cloner\\Stub",
            Self::CutStub => "Symfony\\Component\\VarDumper\\Caster\\CutStub",
            Self::CutArrayStub(_) => "Symfony\\Component\\VarDumper\\Caster\\CutArrayStub",
            Self::ConstStub => "Symfony\\Component\\VarDumper\\Caster\\ConstStub",
            Self::ClassStub => "Symfony\\Component\\VarDumper\\Caster\\ClassStub",
            Self::LinkStub(_) => "Symfony\\Component\\VarDumper\\Caster\\LinkStub",
            Self::EnumStub(_) => "Symfony\\Component\\VarDumper\\Caster\\EnumStub",
            Self::ScalarStub => "Symfony\\Component\\VarDumper\\Caster\\ScalarStub",
            Self::UninitializedStub => "Symfony\\Component\\VarDumper\\Caster\\UninitializedStub",
            Self::VirtualStub => "Symfony\\Component\\VarDumper\\Caster\\VirtualStub",
        }
    }

    /// The parent classes, nearest first (`class_parents()`).
    pub const fn parents(&self) -> &'static [&'static str] {
        const STUB: &str = "Symfony\\Component\\VarDumper\\Cloner\\Stub";
        const CUT: &str = "Symfony\\Component\\VarDumper\\Caster\\CutStub";
        const CONST: &str = "Symfony\\Component\\VarDumper\\Caster\\ConstStub";
        match self {
            Self::Stub => &[],
            Self::CutStub | Self::ConstStub | Self::EnumStub(_) | Self::ScalarStub => &[STUB],
            Self::CutArrayStub(_) => &[CUT, STUB],
            Self::ClassStub | Self::LinkStub(_) | Self::UninitializedStub | Self::VirtualStub => {
                &[CONST, STUB]
            }
        }
    }

    /// Whether the class is a `ConstStub` (it has `__toString()`).
    const fn is_const_stub(&self) -> bool {
        matches!(
            self,
            Self::ConstStub
                | Self::ClassStub
                | Self::LinkStub(_)
                | Self::UninitializedStub
                | Self::VirtualStub
        )
    }
}

/// A stub object: a [`Stub`] of class [`Kind`], shared by every copy of
/// its value.
#[derive(Debug)]
pub struct StubObject {
    kind: Kind,
    stub: Mutex<Stub>,
}

impl StubObject {
    /// A new stub object.
    pub fn new(kind: Kind, stub: Stub) -> Arc<Self> {
        Arc::new(Self {
            kind,
            stub: Mutex::new(stub),
        })
    }

    /// The stub object a value holds, if it holds one.
    pub fn from_value(value: &Value) -> Option<Arc<Self>> {
        match value {
            Value::Object(object) => Self::from_object(object),
            _ => None,
        }
    }

    /// The stub object `object` is, if it is one.
    pub fn from_object(object: &Object) -> Option<Arc<Self>> {
        let any: Arc<dyn Any + Send + Sync> = object.clone();
        any.downcast::<Self>().ok()
    }

    /// The stub object as a value.
    pub fn to_value(self: &Arc<Self>) -> Value {
        Value::Object(self.clone())
    }

    pub const fn kind(&self) -> &Kind {
        &self.kind
    }

    /// The stub's properties, locked for reading or writing.
    pub fn lock(&self) -> MutexGuard<'_, Stub> {
        self.stub.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A copy of the stub's properties.
    pub fn get(&self) -> Stub {
        self.lock().clone()
    }
}

impl PhpObject for StubObject {
    fn class(&self) -> &str {
        self.kind.class()
    }

    fn properties(&self) -> PhpArray {
        let mut a = self.lock().to_array();
        match &self.kind {
            Kind::CutArrayStub(preserved) => {
                a.insert("preservedSubset", Value::Array(preserved.clone()));
            }
            Kind::LinkStub(in_vendor) => a.insert("inVendor", Value::Bool(*in_vendor)),
            Kind::EnumStub(dump_keys) => a.insert("dumpKeys", Value::Bool(*dump_keys)),
            _ => {}
        }
        a
    }

    fn to_php_string(&self) -> Option<PhpString> {
        if !self.kind.is_const_stub() {
            return None;
        }
        Some(crate::string(&self.lock().value))
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.kind
            .parents()
            .iter()
            .any(|p| p.eq_ignore_ascii_case(class))
            || (self.kind.is_const_stub() && class.eq_ignore_ascii_case("Stringable"))
    }
}
