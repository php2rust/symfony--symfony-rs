//! The upstream test fixtures as Rust objects: each PHP class is a
//! [`ClassDef`], a class description ([`ClassInfo`], what PHP's reflection
//! sees) with a Rust body for each method that does something.
//!
//! Upstream: symfony/property-access Tests/Fixtures/AsymmetricVisibility.php Tests/Fixtures/CustomPropertyPath.php Tests/Fixtures/ExtendedUninitializedProperty.php Tests/Fixtures/NonTraversableArrayObject.php Tests/Fixtures/ReadonlyPublicSet.php Tests/Fixtures/ReturnTyped.php Tests/Fixtures/TestAdderRemoverInvalidArgumentLength.php Tests/Fixtures/TestAdderRemoverInvalidMethods.php Tests/Fixtures/TestClass.php Tests/Fixtures/TestClassIsWritable.php Tests/Fixtures/TestClassMagicCall.php Tests/Fixtures/TestClassMagicGet.php Tests/Fixtures/TestClassSetValue.php Tests/Fixtures/TestClassStaticProperty.php Tests/Fixtures/TestClassStaticPropertyArrayObject.php Tests/Fixtures/TestClassStaticPropertyWithAccessors.php Tests/Fixtures/TestClassStaticPropertyWithMagicMethods.php Tests/Fixtures/TestClassTypeErrorInsideCall.php Tests/Fixtures/TestClassTypedProperty.php Tests/Fixtures/TestIgnoreVoidAccessor.php Tests/Fixtures/TestPublicPropertyDynamicallyCreated.php Tests/Fixtures/TestPublicPropertyGetterOnObject.php Tests/Fixtures/TestPublicPropertyGetterOnObjectMagicGet.php Tests/Fixtures/TestSingularAndPluralProps.php Tests/Fixtures/Ticket5775Object.php Tests/Fixtures/TraversableArrayObject.php Tests/Fixtures/TypeHinted.php Tests/Fixtures/UninitializedObjectProperty.php Tests/Fixtures/UninitializedPrivateProperty.php Tests/Fixtures/UninitializedProperty.php Tests/Fixtures/UntypedVirtualProperty.php Tests/TestPluralAdderRemoverAndSetter.php Tests/TestPluralAdderRemoverAndSetterSameSingularAndPlural.php

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Weak};

use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, Hooks, MethodInfo, ParameterInfo, PropertyInfo, PropertyKind, PropertyStore,
    Visibility, engine,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_property_access::PropertyPathInterface;
use php2rs_rustfony_property_access::exception::Error;

pub const NS: &str = "Symfony\\Component\\PropertyAccess\\Tests\\Fixtures\\";
pub const TESTS_NS: &str = "Symfony\\Component\\PropertyAccess\\Tests\\";

/// A method body: `$this` and the arguments.
pub type Body = Arc<dyn Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> + Send + Sync>;

/// A PHP class: its description and its method bodies.
#[derive(Clone)]
pub struct ClassDef {
    pub info: ClassInfo,
    bodies: HashMap<String, Body>,
    get_hooks: HashMap<String, Body>,
    set_hooks: HashMap<String, Body>,
}

impl fmt::Debug for ClassDef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClassDef")
            .field("info", &self.info.name)
            .finish_non_exhaustive()
    }
}

impl ClassDef {
    pub fn new(info: ClassInfo) -> Self {
        Self {
            info,
            bodies: HashMap::new(),
            get_hooks: HashMap::new(),
            set_hooks: HashMap::new(),
        }
    }

    /// A class `info` that extends `parent`, with the parent's bodies.
    pub fn extending(info: ClassInfo, parent: &Self) -> Self {
        Self {
            info: info.extends(&parent.info),
            bodies: parent.bodies.clone(),
            get_hooks: parent.get_hooks.clone(),
            set_hooks: parent.set_hooks.clone(),
        }
    }

    /// The body of `method`.
    #[must_use]
    pub fn body(
        mut self,
        method: &str,
        body: impl Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
    ) -> Self {
        self.bodies
            .insert(method.to_ascii_lowercase(), Arc::new(body));
        self
    }

    /// The `get` hook of `property`.
    #[must_use]
    pub fn get_hook(
        mut self,
        property: &str,
        body: impl Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
    ) -> Self {
        self.get_hooks.insert(property.to_owned(), Arc::new(body));
        self
    }

    /// The `set` hook of `property`.
    #[must_use]
    pub fn set_hook(
        mut self,
        property: &str,
        body: impl Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> + Send + Sync + 'static,
    ) -> Self {
        self.set_hooks.insert(property.to_owned(), Arc::new(body));
        self
    }

    /// `new Class(...$args)`.
    pub fn new_object(&self, args: &[Value]) -> Object {
        let def = Arc::new(self.clone());
        let fixture: Arc<Fixture> = Arc::new_cyclic(|me| Fixture {
            store: PropertyStore::new(&def.info),
            def: def.clone(),
            me: me.clone(),
        });
        if fixture.def.bodies.contains_key("__construct") {
            fixture
                .run("__construct", args)
                .expect("the constructor runs")
                .expect("the constructor returns");
        }
        fixture
    }

    /// `new Class(...$args)` as a value.
    pub fn value(&self, args: &[Value]) -> Value {
        Value::Object(self.new_object(args))
    }
}

/// An object of a [`ClassDef`].
pub struct Fixture {
    def: Arc<ClassDef>,
    store: PropertyStore,
    me: Weak<Self>,
}

impl fmt::Debug for Fixture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fixture")
            .field("class", &self.def.info.name)
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

impl Fixture {
    fn run(&self, method: &str, args: &[Value]) -> Option<Result<Value, Thrown>> {
        let body = self.def.bodies.get(&method.to_ascii_lowercase())?;
        Some(body(&This(self), args))
    }

    fn is_a(&self, class: &str) -> bool {
        self.def.info.is_a(class)
    }
}

/// `$this` inside a method body: reads and writes from the class's own
/// scope.
pub struct This<'a>(&'a Fixture);

impl This<'_> {
    /// `$this->$name` from inside the class.
    pub fn get(&self, name: &str) -> Result<Value, Thrown> {
        if let Some(value) = self.0.store.get(name) {
            return Ok(value);
        }
        let info = &self.0.def.info;
        let declared = info
            .properties
            .iter()
            .chain(&info.parent_private_properties)
            .find(|p| p.name == name);
        match declared {
            Some(property) if property.ty.is_some() => Err(Thrown::new(
                "Error",
                format!(
                    "Typed property {}::${name} must not be accessed before initialization",
                    php2rs_compatibility_tools::value::reflection::display_class_name(
                        &property.class
                    )
                ),
                0,
            )),
            _ => Ok(Value::Null),
        }
    }

    /// `$this->$name = $value` from inside the class.
    pub fn set(&self, name: &str, value: Value) {
        self.0.store.set(name, value);
    }

    /// `$this`.
    pub fn object(&self) -> Object {
        self.0.me.upgrade().expect("the object is alive")
    }

    /// `$this->$name(...$args)`.
    pub fn call(&self, name: &str, args: &[Value]) -> Result<Value, Thrown> {
        engine::call(&self.object(), name, args)
    }

    /// `$this->$property[] = $value`, for an array or an `\ArrayAccess`
    /// object.
    pub fn push(&self, property: &str, value: Value) -> Result<(), Thrown> {
        match self.get(property)? {
            Value::Object(object) => object.offset_set(None, value).unwrap_or(Ok(())),
            Value::Array(mut array) => {
                array.push(value).ok();
                self.set(property, Value::Array(array));
                Ok(())
            }
            _ => {
                self.set(property, Value::Array(PhpArray::list([value])));
                Ok(())
            }
        }
    }
}

impl PhpObject for Fixture {
    fn class(&self) -> &str {
        &self.def.info.name
    }

    fn properties(&self) -> PhpArray {
        engine::public_properties(&self.def.info, &self.store)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.def.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if let Some(result) = self.run(name, arguments) {
            return Some(result);
        }
        // A declared method without a body returns null.
        self.def.info.get_method(name).map(|_| Ok(Value::Null))
    }

    fn hook(&self, name: &str, value: Option<Value>) -> Option<Result<Value, Thrown>> {
        if let Some(value) = value {
            let body = self.def.set_hooks.get(name)?;
            return Some(body(&This(self), &[value]));
        }
        let body = self.def.get_hooks.get(name)?;
        Some(body(&This(self), &[]))
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        if !self.is_a("ArrayAccess") {
            return None;
        }
        self.run("offsetGet", std::slice::from_ref(offset))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        if !self.is_a("ArrayAccess") {
            return None;
        }
        self.run("offsetExists", std::slice::from_ref(offset))
            .map(|r| r.map(|v| v.is_truthy()))
    }

    fn offset_set(&self, offset: Option<&Value>, value: Value) -> Option<Result<(), Thrown>> {
        if !self.is_a("ArrayAccess") {
            return None;
        }
        let offset = offset.cloned().unwrap_or_default();
        self.run("offsetSet", &[offset, value]).map(|r| r.map(drop))
    }

    fn offset_unset(&self, offset: &Value) -> Option<Result<(), Thrown>> {
        if !self.is_a("ArrayAccess") {
            return None;
        }
        self.run("offsetUnset", std::slice::from_ref(offset))
            .map(|r| r.map(drop))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        if !self.is_a("IteratorAggregate") {
            return None;
        }
        match self.run("getIterator", &[])? {
            Ok(Value::Object(iterator)) => iterator.traverse(),
            Ok(_) => Some(Ok(Vec::new())),
            Err(thrown) => Some(Err(thrown)),
        }
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        if !self.is_a("Countable") {
            return None;
        }
        self.run("count", &[]).map(|r| {
            r.map(|v| match v {
                Value::Int(i) => i,
                _ => 0,
            })
        })
    }
}

/// A method from a signature: `name(Type a, b, c=)`, an optional `: type`
/// return type; a parameter ending with `=` is optional (default null).
pub fn method(signature: &str) -> MethodInfo {
    let (name, tail) = signature.split_once('(').expect("a signature");
    let (list, return_type) = tail.split_once(')').expect("a signature");
    let mut method = MethodInfo::new(name);
    for spec in list.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (param, optional) = match spec.strip_suffix('=') {
            Some(p) => (p, true),
            None => (spec, false),
        };
        let mut info = match param.rsplit_once(' ') {
            Some((ty, name)) => ParameterInfo::new(name).typed(ty),
            None => ParameterInfo::new(param),
        };
        if optional {
            info = info.optional(Value::Null);
        }
        method = method.parameter(info);
    }
    if let Some(ty) = return_type.trim().strip_prefix(':') {
        method = method.returns(ty.trim());
    }
    method
}

/// A method with a visibility.
pub fn method_with(signature: &str, visibility: Visibility) -> MethodInfo {
    method(signature).visibility(visibility)
}

/// A property.
pub fn property(name: &str, visibility: Visibility) -> PropertyInfo {
    PropertyInfo::new(name).visibility(visibility)
}

/// `return $this->$property;`
pub fn getter(property: &'static str) -> impl Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> {
    move |this, _| this.get(property)
}

/// `$this->$property = $value;`
pub fn setter(property: &'static str) -> impl Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> {
    move |this, args| {
        this.set(property, args.first().cloned().unwrap_or_default());
        Ok(Value::Null)
    }
}

fn first(args: &[Value]) -> Value {
    args.first().cloned().unwrap_or_default()
}

/// `array_diff($array, [$value])`: the entries whose string form differs.
fn array_diff(array: &Value, value: &Value) -> Value {
    let Value::Array(array) = array else {
        return Value::Array(PhpArray::new());
    };
    let text = |v: &Value| match v {
        Value::String(s) => s.to_string_lossy().into_owned(),
        Value::Int(i) => i.to_string(),
        other => format!("{other:?}"),
    };
    let mut kept = PhpArray::new();
    for (key, item) in array.iter() {
        if text(item) != text(value) {
            kept.insert(key.clone(), item.clone());
        }
    }
    Value::Array(kept)
}

fn class(short: &str) -> ClassInfo {
    ClassInfo::new(&format!("{NS}{short}"))
}

use Visibility::{Private, Protected, Public};

pub fn asymmetric_visibility() -> ClassDef {
    let info = class("AsymmetricVisibility")
        .property(
            property("publicPublic", Public)
                .typed("mixed")
                .default_value(Value::Null),
        )
        .property(
            property("publicProtected", Public)
                .set_visibility(Protected)
                .typed("mixed")
                .default_value(Value::Null),
        )
        .property(
            property("publicPrivate", Public)
                .set_visibility(Private)
                .typed("mixed")
                .default_value(Value::Null),
        )
        .property(
            property("privatePrivate", Private)
                .set_visibility(Private)
                .typed("mixed")
                .default_value(Value::Null),
        )
        .property(
            property("virtualNoSetHook", Public)
                .typed("bool")
                .kind(PropertyKind::Virtual)
                .hooks(Hooks::Get),
        )
        .property(
            property("virtualNoGetHook", Public)
                .typed("bool")
                .kind(PropertyKind::Virtual)
                .hooks(Hooks::Set),
        );
    ClassDef::new(info).get_hook("virtualNoSetHook", |_, _| Ok(Value::Bool(true)))
}

/// `CustomPropertyPath`: a path of index elements.
#[derive(Debug, Clone)]
pub struct CustomPropertyPath {
    elements: Vec<String>,
}

impl CustomPropertyPath {
    pub fn new(elements: &[&str]) -> Self {
        Self {
            elements: elements.iter().map(|e| (*e).to_owned()).collect(),
        }
    }
}

impl PropertyPathInterface for CustomPropertyPath {
    fn to_path_string(&self) -> String {
        self.elements.join(".")
    }

    fn get_length(&self) -> usize {
        self.elements.len()
    }

    fn get_parent(&self) -> Option<Box<dyn PropertyPathInterface>> {
        (self.elements.len() > 1).then(|| {
            Box::new(Self {
                elements: self.elements[..self.elements.len() - 1].to_vec(),
            }) as Box<dyn PropertyPathInterface>
        })
    }

    fn get_elements(&self) -> Vec<String> {
        self.elements.clone()
    }

    fn get_element(&self, index: i64) -> Result<String, Error> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.elements.get(i))
            .cloned()
            .ok_or_else(|| Error::php(Thrown::new("Error", "Undefined array key", 0)))
    }

    fn is_property(&self, _index: i64) -> Result<bool, Error> {
        Ok(false)
    }

    fn is_index(&self, _index: i64) -> Result<bool, Error> {
        Ok(true)
    }

    fn is_null_safe(&self, _index: i64) -> Result<bool, Error> {
        Ok(false)
    }
}

pub fn uninitialized_property() -> ClassDef {
    let info = class("UninitializedProperty")
        .property(property("uninitialized", Public).typed("string"))
        .property(property("privateUninitialized", Private).typed("string"))
        .method(method("getPrivateUninitialized(): string"))
        .method(method(
            "setPrivateUninitialized(string privateUninitialized): void",
        ));
    ClassDef::new(info)
        .body("getPrivateUninitialized", getter("privateUninitialized"))
        .body("setPrivateUninitialized", setter("privateUninitialized"))
}

pub fn extended_uninitialized_property() -> ClassDef {
    ClassDef::extending(
        class("ExtendedUninitializedProperty"),
        &uninitialized_property(),
    )
}

/// An `\ArrayAccess` class over a private `$array`, with or without
/// `\IteratorAggregate`.
fn array_object(short: &str, traversable: bool) -> ClassDef {
    let mut info = class(short)
        .implements("ArrayAccess")
        .implements("Countable")
        .property(property("array", Private))
        .method(method("__construct(?array array=)"))
        .method(method("offsetExists(offset): bool"))
        .method(method("offsetGet(offset): mixed"))
        .method(method("offsetSet(offset, value): void"))
        .method(method("offsetUnset(offset): void"))
        .method(method("count(): int"))
        .method(method("__serialize(): array"))
        .method(method("__unserialize(array data): void"));
    if traversable {
        info = info
            .implements("IteratorAggregate")
            .implements("Traversable")
            .method(method("getIterator(): \\Traversable"));
    }
    let array = |this: &This<'_>| match this.get("array") {
        Ok(Value::Array(array)) => array,
        _ => PhpArray::new(),
    };
    let key = |v: &Value| Key::from_value(v).unwrap_or(Key::Int(0));
    ClassDef::new(info)
        .body("__construct", |this, args| {
            let value = match first(args) {
                Value::Array(a) if !a.is_empty() => Value::Array(a),
                _ => Value::Array(PhpArray::new()),
            };
            this.set("array", value);
            Ok(Value::Null)
        })
        .body("offsetExists", move |this, args| {
            Ok(Value::Bool(array(this).contains_key(&key(&first(args)))))
        })
        .body("offsetGet", move |this, args| {
            Ok(array(this)
                .get(&key(&first(args)))
                .cloned()
                .unwrap_or_default())
        })
        .body("offsetSet", move |this, args| {
            let mut a = array(this);
            let value = args.get(1).cloned().unwrap_or_default();
            if first(args).is_null() {
                a.push(value).ok();
            } else {
                a.insert(key(&first(args)), value);
            }
            this.set("array", Value::Array(a));
            Ok(Value::Null)
        })
        .body("offsetUnset", move |this, args| {
            let mut a = array(this);
            a.remove(&key(&first(args)));
            this.set("array", Value::Array(a));
            Ok(Value::Null)
        })
        .body("getIterator", move |this, _| {
            Ok(Value::new_object(ArrayIterator::new(array(this))))
        })
        .body("count", move |this, _| {
            Ok(Value::Int(i64::try_from(array(this).len()).unwrap_or(0)))
        })
}

pub fn non_traversable_array_object() -> ClassDef {
    array_object("NonTraversableArrayObject", false)
}

pub fn traversable_array_object() -> ClassDef {
    array_object("TraversableArrayObject", true)
}

/// The `$array` of a [`traversable_array_object`] or
/// [`non_traversable_array_object`].
pub fn array_object_contents(object: &Object) -> PhpArray {
    match object.property_store().and_then(|s| s.get("array")) {
        Some(Value::Array(array)) => array,
        _ => PhpArray::new(),
    }
}

pub fn return_typed() -> ClassDef {
    let info = class("ReturnTyped")
        .method(method("getFoos(): array"))
        .method(method("addFoo(\\DateTimeImmutable dateTime)"))
        .method(method("removeFoo(\\DateTimeImmutable dateTime)"))
        .method(method("setName(name): self"));
    ClassDef::new(info)
        .body("getFoos", |_, _| {
            Ok(Value::from("It doesn't respect the return type on purpose"))
        })
        .body("setName", |_, _| {
            Ok(Value::from(
                "This does not respect the return type on purpose.",
            ))
        })
}

pub fn test_adder_remover_invalid_argument_length() -> ClassDef {
    ClassDef::new(
        class("TestAdderRemoverInvalidArgumentLength")
            .method(method("addFoo()"))
            .method(method("removeFoo(var1, var2)"))
            .method(method("setBar(var1, var2)")),
    )
}

pub fn test_adder_remover_invalid_methods() -> ClassDef {
    ClassDef::new(
        class("TestAdderRemoverInvalidMethods")
            .method(method("addFoo(foo)"))
            .method(method("removeBar(foo)")),
    )
}

pub fn test_class() -> ClassDef {
    let mut info = class("TestClass")
        .property(property("publicProperty", Public))
        .property(property("protectedProperty", Protected))
        .property(property("privateProperty", Private));
    for name in [
        "publicAccessor",
        "publicMethodAccessor",
        "publicGetSetter",
        "publicAccessorWithDefaultValue",
        "publicAccessorWithRequiredAndDefaultValue",
        "publicAccessorWithMoreRequiredParameters",
        "publicIsAccessor",
        "publicHasAccessor",
        "publicCanAccessor",
        "publicGetter",
        "date",
    ] {
        info = info.property(property(name, Private));
    }
    let info = info
        .method(method("__construct(value)"))
        .method(method("setPublicAccessor(value)"))
        .method(method("setPublicAccessorWithDefaultValue(value)"))
        .method(method(
            "setPublicAccessorWithRequiredAndDefaultValue(value, optional=)",
        ))
        .method(method(
            "setPublicAccessorWithMoreRequiredParameters(value, needed)",
        ))
        .method(method("getPublicAccessor()"))
        .method(method("isPublicAccessor(param)"))
        .method(method("getPublicAccessorWithDefaultValue()"))
        .method(method("getPublicAccessorWithRequiredAndDefaultValue()"))
        .method(method("getPublicAccessorWithMoreRequiredParameters()"))
        .method(method("setPublicIsAccessor(value)"))
        .method(method("isPublicIsAccessor()"))
        .method(method("setPublicHasAccessor(value)"))
        .method(method("hasPublicHasAccessor()"))
        .method(method("setPublicCanAccessor(value)"))
        .method(method("canPublicCanAccessor()"))
        .method(method("publicGetSetter(value=)"))
        .method(method("getPublicMethodMutator()"))
        .method(method_with("setProtectedAccessor(value)", Protected))
        .method(method_with("getProtectedAccessor()", Protected))
        .method(method_with("setProtectedIsAccessor(value)", Protected))
        .method(method_with("isProtectedIsAccessor()", Protected))
        .method(method_with("setProtectedHasAccessor(value)", Protected))
        .method(method_with("hasProtectedHasAccessor()", Protected))
        .method(method_with("setPrivateAccessor(value)", Private))
        .method(method_with("getPrivateAccessor()", Private))
        .method(method_with("setPrivateIsAccessor(value)", Private))
        .method(method_with("isPrivateIsAccessor()", Private))
        .method(method_with("setPrivateHasAccessor(value)", Private))
        .method(method_with("hasPrivateHasAccessor()", Private))
        .method(method("getPublicGetter()"))
        .method(method("setDate(\\DateTimeInterface date)"))
        .method(method("getDate()"));
    ClassDef::new(info)
        .body("__construct", |this, args| {
            let value = first(args);
            for name in [
                "publicProperty",
                "publicAccessor",
                "publicMethodAccessor",
                "publicGetSetter",
                "publicAccessorWithDefaultValue",
                "publicAccessorWithRequiredAndDefaultValue",
                "publicAccessorWithMoreRequiredParameters",
                "publicIsAccessor",
                "publicHasAccessor",
                "publicCanAccessor",
                "publicGetter",
            ] {
                this.set(name, value.clone());
            }
            Ok(Value::Null)
        })
        .body("setPublicAccessor", setter("publicAccessor"))
        .body(
            "setPublicAccessorWithDefaultValue",
            setter("publicAccessorWithDefaultValue"),
        )
        .body(
            "setPublicAccessorWithRequiredAndDefaultValue",
            setter("publicAccessorWithRequiredAndDefaultValue"),
        )
        .body(
            "setPublicAccessorWithMoreRequiredParameters",
            setter("publicAccessorWithMoreRequiredParameters"),
        )
        .body("getPublicAccessor", getter("publicAccessor"))
        .body("isPublicAccessor", |_, _| {
            Err(Thrown::new(
                "LogicException",
                "This method should never have been called.",
                0,
            ))
        })
        .body(
            "getPublicAccessorWithDefaultValue",
            getter("publicAccessorWithDefaultValue"),
        )
        .body(
            "getPublicAccessorWithRequiredAndDefaultValue",
            getter("publicAccessorWithRequiredAndDefaultValue"),
        )
        .body(
            "getPublicAccessorWithMoreRequiredParameters",
            getter("publicAccessorWithMoreRequiredParameters"),
        )
        .body("setPublicIsAccessor", setter("publicIsAccessor"))
        .body("isPublicIsAccessor", getter("publicIsAccessor"))
        .body("setPublicHasAccessor", setter("publicHasAccessor"))
        .body("hasPublicHasAccessor", getter("publicHasAccessor"))
        .body("setPublicCanAccessor", setter("publicCanAccessor"))
        .body("canPublicCanAccessor", getter("publicCanAccessor"))
        .body("publicGetSetter", |this, args| {
            let value = first(args);
            if !value.is_null() {
                this.set("publicGetSetter", value);
            }
            this.get("publicGetSetter")
        })
        .body("getPublicMethodMutator", getter("publicGetSetter"))
        .body("getProtectedAccessor", |_, _| Ok(Value::from("foobar")))
        .body("isProtectedIsAccessor", |_, _| Ok(Value::from("foobar")))
        .body("hasProtectedHasAccessor", |_, _| Ok(Value::from("foobar")))
        .body("getPrivateAccessor", |_, _| Ok(Value::from("foobar")))
        .body("isPrivateIsAccessor", |_, _| Ok(Value::from("foobar")))
        .body("hasPrivateHasAccessor", |_, _| Ok(Value::from("foobar")))
        .body("getPublicGetter", getter("publicGetter"))
        .body("setDate", setter("date"))
        .body("getDate", getter("date"))
}

/// `new TestClass($value)`.
pub fn new_test_class(value: impl Into<Value>) -> Value {
    test_class().value(&[value.into()])
}

pub fn test_class_is_writable() -> ClassDef {
    let info = class("TestClassIsWritable")
        .property(property("value", Protected))
        .method(method("getValue()"))
        .method(method("__construct(value)"));
    ClassDef::new(info)
        .body("getValue", getter("value"))
        .body("__construct", setter("value"))
}

pub fn test_class_magic_call() -> ClassDef {
    let info = class("TestClassMagicCall")
        .property(property("magicCallProperty", Private))
        .method(method("__construct(value)"))
        .method(method("__call(string method, array args)"));
    ClassDef::new(info)
        .body("__construct", setter("magicCallProperty"))
        .body("__call", |this, args| {
            let method = first(args);
            let name = match &method {
                Value::String(s) => s.to_string_lossy().into_owned(),
                _ => String::new(),
            };
            match name.as_str() {
                "getMagicCallProperty" => this.get("magicCallProperty"),
                "getConstantMagicCallProperty" => Ok(Value::from("constant value")),
                "setMagicCallProperty" => {
                    let value = match args.get(1) {
                        Some(Value::Array(a)) => {
                            a.values().next().cloned().unwrap_or(Value::Bool(false))
                        }
                        _ => Value::Bool(false),
                    };
                    this.set("magicCallProperty", value);
                    Ok(Value::Null)
                }
                _ => Ok(Value::Null),
            }
        })
}

pub fn test_class_magic_get() -> ClassDef {
    let info = class("TestClassMagicGet")
        .property(property("magicProperty", Private))
        .property(property("publicProperty", Public))
        .method(method("__construct(value)"))
        .method(method("__set(string property, value): void"))
        .method(method("__get(string property)"))
        .method(method("__isset(string property): bool"));
    let name = |args: &[Value]| match args.first() {
        Some(Value::String(s)) => s.to_string_lossy().into_owned(),
        _ => String::new(),
    };
    ClassDef::new(info)
        .body("__construct", setter("magicProperty"))
        .body("__set", move |this, args| {
            if name(args) == "magicProperty" {
                this.set("magicProperty", args.get(1).cloned().unwrap_or_default());
            }
            Ok(Value::Null)
        })
        .body("__get", move |this, args| match name(args).as_str() {
            "magicProperty" => this.get("magicProperty"),
            "constantMagicProperty" => Ok(Value::from("constant value")),
            _ => Ok(Value::Null),
        })
        .body("__isset", move |_, args| {
            Ok(Value::Bool(matches!(
                name(args).as_str(),
                "magicProperty" | "constantMagicProperty"
            )))
        })
}

pub fn test_class_set_value() -> ClassDef {
    let info = class("TestClassSetValue")
        .property(property("value", Protected))
        .method(method("getValue()"))
        .method(method("setValue(value)"))
        .method(method("__construct(value)"))
        .method(method_with("setFoo()", Private));
    ClassDef::new(info)
        .body("getValue", getter("value"))
        .body("setValue", setter("value"))
        .body("__construct", setter("value"))
}

pub fn test_class_type_error_inside_call() -> ClassDef {
    let info = class("TestClassTypeErrorInsideCall")
        .method(method("expectsDateTime(\\DateTimeImmutable date)"))
        .method(method("getProperty()"))
        .method(method("setProperty(property)"));
    ClassDef::new(info).body("setProperty", |this, _| {
        // throws TypeError
        this.call("expectsDateTime", &[Value::Null])
    })
}

pub fn test_class_typed_property() -> ClassDef {
    ClassDef::new(
        class("TestClassTypedProperty").property(property("publicProperty", Public).typed("float")),
    )
}

pub fn test_ignore_void_accessor() -> ClassDef {
    let mut info = class("TestIgnoreVoidAccessor");
    for name in ["setValue", "setterValue", "neverValue", "normalValue"] {
        info = info.property(
            property(name, Public)
                .typed("bool")
                .default_value(Value::Bool(false)),
        );
    }
    let info = info
        .method(method("setValue(): void"))
        .method(method("setSetterValue(): void"))
        .method(method("setNeverValue(): never"))
        .method(method("setUndefinedValue(): void"));
    ClassDef::new(info)
        .body("setValue", |this, _| {
            this.set("setValue", Value::Bool(true));
            Ok(Value::Null)
        })
        .body("setSetterValue", |this, _| {
            this.set("setterValue", Value::Bool(true));
            Ok(Value::Null)
        })
        .body("setNeverValue", |_, _| {
            panic!("setNeverValue() exits the process; it must not be called")
        })
}

pub fn test_public_property_dynamically_created() -> ClassDef {
    let info = class("TestPublicPropertyDynamicallyCreated")
        .allow_dynamic_properties()
        .method(method("__construct(string bar)"));
    ClassDef::new(info).body("__construct", setter("foo"))
}

pub fn test_public_property_getter_on_object() -> ClassDef {
    ClassDef::new(
        class("TestPublicPropertyGetterOnObject")
            .property(property("a", Public).default_value(Value::from("A")))
            .property(property("b", Private).default_value(Value::from("B"))),
    )
}

pub fn test_public_property_getter_on_object_magic_get() -> ClassDef {
    let info = class("TestPublicPropertyGetterOnObjectMagicGet")
        .property(property("a", Public).default_value(Value::from("A")))
        .property(property("b", Private).default_value(Value::from("B")))
        .method(method("__get(property)"));
    ClassDef::new(info).body("__get", |this, args| match args.first() {
        Some(Value::String(s)) if s.to_string_lossy() == "b" => this.get("b"),
        _ => Ok(Value::Null),
    })
}

pub fn test_singular_and_plural_props() -> ClassDef {
    let info = class("TestSingularAndPluralProps")
        .property(property("email", Private))
        .property(property("emails", Private).default_value(Value::Array(PhpArray::new())))
        .method(method("getEmail(): ?string"))
        .method(method("setEmail(?string email)"))
        .method(method("getEmails(): array"))
        .method(method("addEmail(string email)"))
        .method(method("removeEmail(string email)"));
    ClassDef::new(info)
        .body("getEmail", getter("email"))
        .body("setEmail", setter("email"))
        .body("getEmails", getter("emails"))
        .body("addEmail", |this, args| {
            this.push("emails", first(args))?;
            Ok(Value::Null)
        })
        .body("removeEmail", |this, args| {
            this.set("emails", array_diff(&this.get("emails")?, &first(args)));
            Ok(Value::Null)
        })
}

pub fn ticket5775_object() -> ClassDef {
    let info = class("Ticket5775Object")
        .property(property("property", Private))
        .method(method("getProperty()"))
        .method(method_with("setProperty()", Private))
        .method(method("__set(string property, value): void"));
    ClassDef::new(info)
        .body("getProperty", getter("property"))
        .body("__set", |this, args| {
            if let Some(Value::String(name)) = args.first() {
                this.set(
                    &name.to_string_lossy(),
                    args.get(1).cloned().unwrap_or_default(),
                );
            }
            Ok(Value::Null)
        })
}

pub fn type_hinted() -> ClassDef {
    let info = class("TypeHinted")
        .property(property("date", Private))
        .property(property("countable", Private))
        .method(method("setDate(\\DateTimeImmutable date)"))
        .method(method("setDateMutable(\\DateTime date)"))
        .method(method("getDate()"))
        .method(method("getCountable(): \\Countable"))
        .method(method("setCountable(\\Countable countable)"));
    ClassDef::new(info)
        .body("setDate", setter("date"))
        .body("setDateMutable", setter("date"))
        .body("getDate", getter("date"))
        .body("getCountable", getter("countable"))
        .body("setCountable", setter("countable"))
}

pub fn uninitialized_object_property() -> ClassDef {
    let info = class("UninitializedObjectProperty")
        .property(property("uninitialized", Public).typed("\\DateTimeInterface"))
        .property(property("privateUninitialized", Private).typed("\\DateTimeInterface"))
        .method(method("getPrivateUninitialized(): string"))
        .method(method(
            "setPrivateUninitialized(string privateUninitialized): void",
        ));
    ClassDef::new(info)
        .body("getPrivateUninitialized", getter("privateUninitialized"))
        .body("setPrivateUninitialized", setter("privateUninitialized"))
}

pub fn uninitialized_private_property() -> ClassDef {
    let info = class("UninitializedPrivateProperty")
        .property(property("uninitialized", Private))
        .method(method("getUninitialized(): array"));
    ClassDef::new(info).body("getUninitialized", getter("uninitialized"))
}

/// A plural adder, remover and setter class (`emails` or `aircraft`).
fn plural_adder_remover_and_setter(
    class_name: &str,
    plural: &'static str,
    singular: &str,
    set_to: &'static str,
) -> ClassDef {
    let info = ClassInfo::new(&format!("{TESTS_NS}{class_name}"))
        .property(
            property(plural, Private)
                .typed("array")
                .default_value(Value::Array(PhpArray::new())),
        )
        .method(method(&format!("get{}()", ucfirst(plural))))
        .method(method(&format!("set{}(array {plural})", ucfirst(plural))))
        .method(method(&format!("add{}({singular})", ucfirst(singular))))
        .method(method(&format!("remove{}({singular})", ucfirst(singular))));
    ClassDef::new(info)
        .body(&format!("get{}", ucfirst(plural)), getter(plural))
        .body(&format!("set{}", ucfirst(plural)), move |this, _| {
            this.set(plural, Value::Array(PhpArray::list([Value::from(set_to)])));
            Ok(Value::Null)
        })
        .body(&format!("add{}", ucfirst(singular)), move |this, args| {
            this.push(plural, first(args))?;
            Ok(Value::Null)
        })
        .body(
            &format!("remove{}", ucfirst(singular)),
            move |this, args| {
                this.set(plural, array_diff(&this.get(plural)?, &first(args)));
                Ok(Value::Null)
            },
        )
}

fn ucfirst(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

pub fn test_plural_adder_remover_and_setter() -> ClassDef {
    plural_adder_remover_and_setter(
        "TestPluralAdderRemoverAndSetter",
        "emails",
        "email",
        "foo@email.com",
    )
}

pub fn test_plural_adder_remover_and_setter_same_singular_and_plural() -> ClassDef {
    plural_adder_remover_and_setter(
        "TestPluralAdderRemoverAndSetterSameSingularAndPlural",
        "aircraft",
        "aircraft",
        "plane",
    )
}

/// A string value.
pub fn s(text: &str) -> Value {
    Value::from(text)
}

/// `(object) $properties`.
pub fn object(properties: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (name, value) in properties {
        array.insert(*name, value.clone());
    }
    php2rs_compatibility_tools::value::object::StdClass::object(array)
}

/// An array with string keys.
pub fn array(entries: &[(&str, Value)]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(*key, value.clone());
    }
    Value::Array(array)
}

/// A list.
pub fn list(values: &[Value]) -> Value {
    Value::Array(PhpArray::list(values.iter().cloned()))
}

/// `ReadonlyPublicSet`: `public(set) readonly ?string $publicSet`.
pub fn readonly_public_set() -> ClassDef {
    ClassDef::new(
        class("ReadonlyPublicSet").property(
            property("publicSet", Public)
                .set_visibility(Public)
                .typed("?string")
                .kind(PropertyKind::Readonly),
        ),
    )
}

/// `UntypedVirtualProperty`: `public $virtualNull { get => null; }`.
pub fn untyped_virtual_property() -> ClassDef {
    let info = class("UntypedVirtualProperty").property(
        property("virtualNull", Public)
            .kind(PropertyKind::Virtual)
            .hooks(Hooks::Get),
    );
    ClassDef::new(info).get_hook("virtualNull", |_, _| Ok(Value::Null))
}

/// `public static string $staticProperty = 'static'`. An object holds no
/// static property, so a write to it would show in its store.
fn static_property() -> PropertyInfo {
    property("staticProperty", Public)
        .kind(PropertyKind::Static)
        .typed("string")
        .default_value(s("static"))
}

pub fn test_class_static_property() -> ClassDef {
    ClassDef::new(class("TestClassStaticProperty").property(static_property()))
}

fn static_property_and_written(short: &str) -> ClassInfo {
    class(short).property(static_property()).property(
        property("written", Public)
            .typed("array")
            .default_value(Value::Array(PhpArray::new())),
    )
}

pub fn test_class_static_property_with_accessors() -> ClassDef {
    let info = static_property_and_written("TestClassStaticPropertyWithAccessors")
        .method(method("getStaticProperty(): string"))
        .method(method("setStaticProperty(string value): void"));
    ClassDef::new(info)
        .body("getStaticProperty", |_, _| Ok(s("from-getter")))
        .body("setStaticProperty", |this, args| {
            this.push("written", first(args))?;
            Ok(Value::Null)
        })
}

pub fn test_class_static_property_with_magic_methods() -> ClassDef {
    let info = static_property_and_written("TestClassStaticPropertyWithMagicMethods")
        .method(method("__get(string name): mixed"))
        .method(method("__set(string name, mixed value): void"));
    ClassDef::new(info)
        .body("__get", |_, _| Ok(s("from-magic")))
        .body("__set", |this, args| {
            this.push("written", args.get(1).cloned().unwrap_or_default())?;
            Ok(Value::Null)
        })
}

/// `new TestClassStaticPropertyArrayObject($array,
/// \ArrayObject::ARRAY_AS_PROPS)`: an `\ArrayObject` over a private
/// `$array`.
pub fn test_class_static_property_array_object(entries: PhpArray) -> Object {
    let mut def = traversable_array_object();
    def.info.name = format!("{NS}TestClassStaticPropertyArrayObject");
    def.info = def
        .info
        .implements("ArrayObject")
        .property(static_property())
        .method(method("getFlags(): int"));
    def.body("getFlags", |_, _| {
        Ok(Value::Int(ArrayObject::ARRAY_AS_PROPS))
    })
    .new_object(&[Value::Array(entries)])
}

/// UnreferenceableArrays.php, without `withReferenceHook`: a `get` hook
/// that returns by reference cannot be described.
pub fn unreferenceable_arrays() -> ClassDef {
    let array = || array(&[("foo", array(&[("bar", Value::Int(1))]))]);
    let info = class("UnreferenceableArrays")
        .property(
            property("withSetter", Public)
                .set_visibility(Private)
                .typed("array")
                .default_value(array()),
        )
        .property(
            property("withSetHook", Public)
                .typed("array")
                .hooks(Hooks::Set)
                .default_value(array()),
        )
        .property(
            property("notWritable", Public)
                .set_visibility(Private)
                .typed("array")
                .default_value(array()),
        )
        .method(method("setWithSetter(array withSetter)"));
    ClassDef::new(info)
        .body("setWithSetter", setter("withSetter"))
        .set_hook("withSetHook", |this, args| {
            // array_change_key_case($value)
            let mut lower = PhpArray::new();
            if let Value::Array(array) = &args[0] {
                for (key, value) in array.iter() {
                    let key = match key {
                        Key::Str(key) => Key::from_bytes(&key.as_bytes().to_ascii_lowercase()),
                        Key::Int(_) => key.clone(),
                    };
                    lower.insert(key, value.clone());
                }
            }
            this.set("withSetHook", Value::Array(lower));
            Ok(Value::Null)
        })
}
