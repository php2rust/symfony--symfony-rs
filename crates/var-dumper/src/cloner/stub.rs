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
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo};
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, PhpString, Value};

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

/// The default of a declared property, as `Stub::__serialize()` reads it
/// from reflection.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyDefault {
    /// The declared default (`null` for an untyped property without one).
    Value(Value),
    /// A typed property without a default (upstream's `$noDefault`).
    None,
}

/// `Stub::__serialize()`: the initialized properties (`None` is an
/// uninitialized one, which `foreach ($this ...)` skips) whose value is not
/// identical to their default, and every one without a default.
pub fn serialize_properties(properties: &[(&str, Option<Value>, PropertyDefault)]) -> PhpArray {
    let mut data = PhpArray::new();
    for (name, value, default) in properties {
        let Some(value) = value else {
            continue;
        };
        let keep = match default {
            PropertyDefault::None => true,
            PropertyDefault::Value(d) => !d.identical(value),
        };
        if keep {
            data.insert(*name, value.clone());
        }
    }
    data
}

impl Stub {
    /// `Stub`'s declared properties with their values and defaults.
    pub fn declared_properties(&self) -> Vec<(&'static str, Option<Value>, PropertyDefault)> {
        let defaults = Self::default().to_array();
        self.to_array()
            .iter()
            .filter_map(|(k, v)| {
                let name = DECLARED
                    .iter()
                    .find(|n| php2rs_compatibility_tools::value::Key::from(**n) == *k)?;
                let default = defaults.get(k).cloned().unwrap_or(Value::Null);
                Some((*name, Some(v.clone()), PropertyDefault::Value(default)))
            })
            .collect()
    }

    /// `unserialize()` of a `Stub` without `__unserialize()`: the defaults,
    /// then each serialized property set (a property of the wrong type
    /// keeps its default).
    pub fn from_serialized(properties: &PhpArray) -> Self {
        let mut stub = Self::default();
        let int = |name: &str, default: i64| match properties
            .get(&php2rs_compatibility_tools::value::Key::from(name))
        {
            Some(Value::Int(i)) => *i,
            _ => default,
        };
        stub.r#type = int("type", stub.r#type);
        if let Some(class) = properties.get(&php2rs_compatibility_tools::value::Key::from("class"))
        {
            stub.class = class.clone();
        }
        if let Some(value) = properties.get(&php2rs_compatibility_tools::value::Key::from("value"))
        {
            stub.value = value.clone();
        }
        stub.cut = int("cut", 0);
        stub.handle = int("handle", 0);
        stub.ref_count = int("refCount", 0);
        stub.position = int("position", 0);
        if let Some(Value::Array(attr)) =
            properties.get(&php2rs_compatibility_tools::value::Key::from("attr"))
        {
            stub.attr = attr.clone();
        }
        stub
    }
}

/// `Stub`'s declared property names, in declaration order.
const DECLARED: [&str; 8] = [
    "type", "class", "value", "cut", "handle", "refCount", "position", "attr",
];

/// Lets `unserialize()` make `Stub`s and `ClassDumpStub`s (the classes
/// `DumpServer` allows besides `Data`).
pub fn allow_unserialize(classes: &mut php2rs_compatibility_tools::value::serialize::Classes) {
    for kind in [Kind::Stub, Kind::ClassDumpStub] {
        let class = kind.class();
        classes.allow_with(
            class,
            Arc::new(move |properties| {
                let object: Object =
                    StubObject::new(kind.clone(), Stub::from_serialized(&properties));
                object
            }),
        );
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
    ImgStub,
    ClassStub,
    /// `LinkStub::$inVendor`.
    LinkStub(bool),
    /// `EnumStub::$dumpKeys`.
    EnumStub(bool),
    ScalarStub,
    UninitializedStub,
    VirtualStub,
    /// `TraceStub`'s own properties.
    TraceStub(TraceOptions),
    /// `FrameStub::$keepArgs` and `FrameStub::$inTraceStub` (its
    /// `dumpKeys` is always `true`).
    FrameStub {
        keep_args: bool,
        in_trace_stub: bool,
        /// `FrameStub::$srcContext`: `None` is `ExceptionCaster::$srcContext`.
        src_context: Option<i64>,
    },
    /// `PreviousExceptionStub::$sharedFrames`: a previous exception, dumped
    /// without the trace frames that its wrapper also has.
    PreviousExceptionStub(i64),
    /// `ArgsStub`: `EnumStub::$dumpKeys`.
    ArgsStub(bool),
    ClassDumpStub,
}

/// The properties `TraceStub` adds to `Stub`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceOptions {
    pub keep_args: bool,
    pub slice_offset: i64,
    pub slice_length: Option<i64>,
    pub numbering_offset: i64,
    /// The source lines around each frame's line; `None` is
    /// `ExceptionCaster::$srcContext`.
    pub src_context: Option<i64>,
}

impl Default for TraceOptions {
    /// `new TraceStub($trace)`: arguments kept, no slice.
    fn default() -> Self {
        Self {
            keep_args: true,
            slice_offset: 0,
            slice_length: None,
            numbering_offset: 0,
            src_context: None,
        }
    }
}

impl Kind {
    /// The class name, as `get_class()` gives it.
    pub const fn class(&self) -> &'static str {
        match self {
            Self::Stub => "Symfony\\Component\\VarDumper\\Cloner\\Stub",
            Self::CutStub => "Symfony\\Component\\VarDumper\\Caster\\CutStub",
            Self::CutArrayStub(_) => "Symfony\\Component\\VarDumper\\Caster\\CutArrayStub",
            Self::ConstStub => "Symfony\\Component\\VarDumper\\Caster\\ConstStub",
            Self::ImgStub => "Symfony\\Component\\VarDumper\\Caster\\ImgStub",
            Self::ClassStub => "Symfony\\Component\\VarDumper\\Caster\\ClassStub",
            Self::LinkStub(_) => "Symfony\\Component\\VarDumper\\Caster\\LinkStub",
            Self::EnumStub(_) => "Symfony\\Component\\VarDumper\\Caster\\EnumStub",
            Self::ScalarStub => "Symfony\\Component\\VarDumper\\Caster\\ScalarStub",
            Self::UninitializedStub => "Symfony\\Component\\VarDumper\\Caster\\UninitializedStub",
            Self::VirtualStub => "Symfony\\Component\\VarDumper\\Caster\\VirtualStub",
            Self::TraceStub(_) => "Symfony\\Component\\VarDumper\\Caster\\TraceStub",
            Self::FrameStub { .. } => "Symfony\\Component\\VarDumper\\Caster\\FrameStub",
            Self::PreviousExceptionStub(_) => {
                "Symfony\\Component\\VarDumper\\Caster\\PreviousExceptionStub"
            }
            Self::ArgsStub(_) => "Symfony\\Component\\VarDumper\\Caster\\ArgsStub",
            Self::ClassDumpStub => "Symfony\\Component\\VarDumper\\Caster\\ClassDumpStub",
        }
    }

    /// The `&'static` name of a stub class given by name.
    fn class_of(name: &str) -> &'static str {
        [
            Self::Stub,
            Self::CutStub,
            Self::CutArrayStub(PhpArray::new()),
            Self::ConstStub,
            Self::ImgStub,
            Self::ClassStub,
            Self::LinkStub(false),
            Self::EnumStub(true),
            Self::ScalarStub,
            Self::UninitializedStub,
            Self::VirtualStub,
            Self::TraceStub(TraceOptions::default()),
            Self::FrameStub {
                keep_args: true,
                in_trace_stub: false,
                src_context: None,
            },
            Self::PreviousExceptionStub(0),
            Self::ArgsStub(true),
            Self::ClassDumpStub,
        ]
        .iter()
        .map(Self::class)
        .find(|class| *class == name)
        .unwrap_or("")
    }

    /// The parent classes, nearest first (`class_parents()`).
    pub const fn parents(&self) -> &'static [&'static str] {
        const STUB: &str = "Symfony\\Component\\VarDumper\\Cloner\\Stub";
        const CUT: &str = "Symfony\\Component\\VarDumper\\Caster\\CutStub";
        const CONST: &str = "Symfony\\Component\\VarDumper\\Caster\\ConstStub";
        const ENUM: &str = "Symfony\\Component\\VarDumper\\Caster\\EnumStub";
        match self {
            Self::Stub => &[],
            Self::CutStub
            | Self::ConstStub
            | Self::EnumStub(_)
            | Self::ScalarStub
            | Self::TraceStub(_)
            | Self::PreviousExceptionStub(_)
            | Self::ClassDumpStub => &[STUB],
            Self::FrameStub { .. } | Self::ArgsStub(_) => &[ENUM, STUB],
            Self::CutArrayStub(_) => &[CUT, STUB],
            Self::ClassStub
            | Self::ImgStub
            | Self::LinkStub(_)
            | Self::UninitializedStub
            | Self::VirtualStub => &[CONST, STUB],
        }
    }

    /// `EnumStub::$dumpKeys`, for an `EnumStub` or a subclass of it.
    pub const fn dump_keys(&self) -> Option<bool> {
        match self {
            Self::EnumStub(dump_keys) | Self::ArgsStub(dump_keys) => Some(*dump_keys),
            Self::FrameStub { .. } => Some(true),
            _ => None,
        }
    }

    /// Whether the class is a `ConstStub` (it has `__toString()`).
    const fn is_const_stub(&self) -> bool {
        matches!(
            self,
            Self::ConstStub
                | Self::ImgStub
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

    fn class_info(&self) -> Option<&ClassInfo> {
        CLASS_INFO.get(self.kind.class())
    }

    fn properties(&self) -> PhpArray {
        let mut a = self.lock().to_array();
        match &self.kind {
            Kind::CutArrayStub(preserved) => {
                a.insert("preservedSubset", Value::Array(preserved.clone()));
            }
            Kind::LinkStub(in_vendor) => a.insert("inVendor", Value::Bool(*in_vendor)),
            Kind::EnumStub(dump_keys) | Kind::ArgsStub(dump_keys) => {
                a.insert("dumpKeys", Value::Bool(*dump_keys));
            }
            Kind::FrameStub {
                keep_args,
                in_trace_stub,
                src_context,
            } => {
                a.insert("dumpKeys", Value::Bool(true));
                a.insert("keepArgs", Value::Bool(*keep_args));
                a.insert("inTraceStub", Value::Bool(*in_trace_stub));
                a.insert("srcContext", src_context.map_or(Value::Null, Value::Int));
            }
            Kind::PreviousExceptionStub(shared_frames) => {
                a.insert("sharedFrames", Value::Int(*shared_frames));
            }
            Kind::TraceStub(options) => {
                a.insert("keepArgs", Value::Bool(options.keep_args));
                a.insert("sliceOffset", Value::Int(options.slice_offset));
                a.insert(
                    "sliceLength",
                    options.slice_length.map_or(Value::Null, Value::Int),
                );
                a.insert("numberingOffset", Value::Int(options.numbering_offset));
                a.insert(
                    "srcContext",
                    options.src_context.map_or(Value::Null, Value::Int),
                );
            }
            _ => {}
        }
        a
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        // `Stub` itself; the casters' subclasses keep the default
        // serialization of all their properties (README.md).
        (self.kind == Kind::Stub).then(|| serialize_properties(&self.lock().declared_properties()))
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

/// The declared (public) properties of `Stub` and its subclasses, so a
/// stub dumped on its own shows them as declared, not dynamic, ones.
static CLASS_INFO: LazyLock<HashMap<&'static str, ClassInfo>> = LazyLock::new(|| {
    let declare = |info: ClassInfo, properties: &[(&str, &str)]| {
        properties.iter().fold(info, |info, (name, ty)| {
            info.property(PropertyInfo::new(name).typed(ty))
        })
    };
    let stub = declare(
        ClassInfo::new(Kind::Stub.class()),
        &[
            ("type", "int"),
            ("class", "string|int|null"),
            ("value", "mixed"),
            ("cut", "int"),
            ("handle", "int"),
            ("refCount", "int"),
            ("position", "int"),
            ("attr", "array"),
        ],
    );
    let child = |kind: &Kind, parent: &ClassInfo, properties: &[(&str, &str)]| {
        declare(ClassInfo::new(kind.class()).extends(parent), properties)
    };
    let cut = child(&Kind::CutStub, &stub, &[]);
    let const_stub = child(&Kind::ConstStub, &stub, &[]);
    let enum_stub = child(&Kind::EnumStub(true), &stub, &[("dumpKeys", "bool")]);
    let mut all = vec![
        child(
            &Kind::CutArrayStub(PhpArray::new()),
            &cut,
            &[("preservedSubset", "array")],
        ),
        child(&Kind::ClassStub, &const_stub, &[]),
        child(&Kind::LinkStub(false), &const_stub, &[("inVendor", "bool")]),
        child(&Kind::ScalarStub, &stub, &[]),
        child(&Kind::UninitializedStub, &const_stub, &[]),
        child(&Kind::VirtualStub, &const_stub, &[]),
        child(
            &Kind::TraceStub(TraceOptions::default()),
            &stub,
            &[
                ("keepArgs", "bool"),
                ("sliceOffset", "int"),
                ("sliceLength", "?int"),
                ("numberingOffset", "int"),
                ("srcContext", "?int"),
            ],
        ),
        child(
            &Kind::FrameStub {
                keep_args: true,
                in_trace_stub: false,
                src_context: None,
            },
            &enum_stub,
            &[
                ("keepArgs", "bool"),
                ("inTraceStub", "bool"),
                ("srcContext", "?int"),
            ],
        ),
        child(
            &Kind::PreviousExceptionStub(0),
            &stub,
            &[("sharedFrames", "int")],
        ),
        child(&Kind::ArgsStub(true), &enum_stub, &[]),
    ];
    all.extend([stub, cut, const_stub, enum_stub]);
    all.into_iter()
        .map(|info| {
            let class = Kind::class_of(&info.name);
            (class, info)
        })
        .collect()
});
