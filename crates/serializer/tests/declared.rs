//! The classes symfony/serializer's tests declare (`Tests/Fixtures`,
//! `Tests/Normalizer/Features`, `Tests/Dummy` and the named classes inside
//! the test files), declared in the class table as PHP reflects them, with
//! their attributes, and with objects that run their methods.
//!
//! `oracle/recorders/serializer_fixtures.php` records the classes into
//! `tests/data/fixtures.json`. A method body made of plain statements
//! (`return $this->foo;`, `$this->foo = $foo;`, `parent::__construct(...)`)
//! is recorded as those statements and runs here as they say; the other
//! bodies are Rust functions in [`bodies`]. A class the tests give a Rust
//! object of their own ([`RUST_CLASSES`]) is not declared here.
//!
//! Upstream: none

pub mod bodies;

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, PoisonError, RwLock, Weak};

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::reflection::types::{self, Scope};
use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, Hooks, MethodInfo, ParameterInfo, ParameterKind, PropertyInfo,
    PropertyKind, PropertyStore, Type as ReflectionType, Visibility, engine,
};
use php2rs_compatibility_tools::value::{
    Object, PhpArray, PhpObject, PhpString, Thrown, Value, vectors,
};
use php2rs_rustfony_serializer::php::attribute::{self, Attribute, ClassAttributes};
use serde_json::Value as Json;
use symfony_type_info::TypeIdentifier;
use symfony_type_info::class_table::{self, AttributeSource, ClassKind, ClassSource};
use symfony_type_info::type_context_factory::collect_uses;

/// The namespace of the test classes.
pub const TESTS: &str = "Symfony\\Component\\Serializer\\Tests\\";

/// The namespace of `Tests/Fixtures`.
pub const FIXTURES: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\";

/// The classes the tests give Rust objects of their own
/// (`tests/fixtures.rs` and the test files that declare them).
const RUST_CLASSES: &[&str] = &[
    "Fixtures\\ScalarDummy",
    "Fixtures\\Dummy",
    "Fixtures\\TraversableDummy",
    "Fixtures\\ScalarTraversableDummy",
    "Fixtures\\NormalizableTraversableDummy",
    "Fixtures\\DenormalizableDummy",
    "Dummy\\DummyClassOne",
    "Dummy\\DummyClassTwo",
];

/// `Tests\$name::class`.
pub fn class(name: &str) -> String {
    format!("{TESTS}{name}")
}

/// `Tests\Fixtures\$name::class`.
pub fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
}

/// A method body written in Rust: `$this` (null for a static method) and
/// the arguments, defaults filled in.
pub type RustBody = fn(&This<'_>, &[Value]) -> Result<Value, Thrown>;

/// A recorded expression.
#[derive(Debug, Clone)]
enum Expr {
    /// `$this->name`.
    This(String),
    /// `$name`.
    Var(String),
    /// A constant expression's value.
    Value(Value),
}

/// A recorded statement.
#[derive(Debug, Clone)]
enum Stmt {
    Return(Option<Expr>),
    Assign(String, Expr),
    Push(String, Expr),
    Parent(String, Vec<Expr>),
}

/// How a method runs.
#[derive(Clone)]
enum Body {
    Statements(Vec<Stmt>),
    Rust(RustBody),
    /// A body neither recorded nor written in Rust.
    Missing,
}

/// A recorded class.
pub struct ClassDef {
    pub info: ClassInfo,
    /// The bodies of the methods it declares (traits' included), by
    /// lower-case name.
    bodies: HashMap<String, Body>,
    abstract_class: bool,
    /// The constructor-promoted properties it declares.
    promoted: Vec<String>,
}

impl fmt::Debug for ClassDef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClassDef")
            .field("info", &self.info.name)
            .finish_non_exhaustive()
    }
}

/// Every recorded class, by lower-case name.
static CLASSES: LazyLock<HashMap<String, Arc<ClassDef>>> = LazyLock::new(load);

fn key(name: &str) -> String {
    name.trim_start_matches('\\').to_ascii_lowercase()
}

/// The classes the tests define in Rust (anonymous classes and the
/// like), by lower-case name.
static DEFINED: LazyLock<RwLock<HashMap<String, Arc<ClassDef>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// A recorded or defined class.
fn lookup(name: &str) -> Option<Arc<ClassDef>> {
    let name = key(name);
    CLASSES.get(&name).cloned().or_else(|| {
        DEFINED
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&name)
            .cloned()
    })
}

/// The recorded (or defined) class `name`.
///
/// # Panics
///
/// When the class was neither recorded nor defined.
pub fn def(name: &str) -> Arc<ClassDef> {
    declare();
    lookup(name).unwrap_or_else(|| panic!("class {name} was not recorded"))
}

/// Defines a class the recording does not have (an anonymous class of a
/// test): `info` as PHP reflects it, the bodies of its methods, the
/// attributes of the class, its properties and methods. Declares it in
/// the class table and registers how to create its objects.
pub fn define(
    info: ClassInfo,
    bodies: &[(&str, RustBody)],
    attributes: ClassAttributes,
) -> Arc<ClassDef> {
    define_with_source(info, bodies, attributes, ClassSource::default())
}

/// [`define`] with what PHP reads from the class's source: doc comments,
/// constants.
pub fn define_with_source(
    info: ClassInfo,
    bodies: &[(&str, RustBody)],
    attributes: ClassAttributes,
    source: ClassSource,
) -> Arc<ClassDef> {
    declare();
    let promoted = Vec::new();
    let mut map: HashMap<String, Body> = HashMap::new();
    for (name, body) in bodies {
        map.insert(name.to_ascii_lowercase(), Body::Rust(*body));
    }
    let def = Arc::new(ClassDef {
        info,
        bodies: map,
        abstract_class: false,
        promoted,
    });
    let name = def.info.name.clone();
    DEFINED
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key(&name), def.clone());
    class_table::declare_with_source(def.info.clone(), ClassKind::Class, source);
    attribute::declare(&name, attributes);
    let instantiate = def.clone();
    php2rs_rustfony_serializer::php::register_class(
        &name,
        Arc::new(move || instantiate.instantiate()),
    );
    def
}

/// The name PHP gives an anonymous class declared in `file` at `line`.
pub fn anonymous(file: &str, line: u32) -> String {
    format!("class@anonymous\0{file}:{line}$0")
}

/// A method from a signature: `name(Type a, b, c=)`, an optional `: type`
/// return type; a parameter ending with `=` is optional (default null),
/// `...name` is variadic; a `static ` prefix makes it static; `private `
/// and `protected ` set the visibility.
pub fn signature(class: &str, signature: &str) -> MethodInfo {
    let mut signature = signature.trim();
    let mut visibility = Visibility::Public;
    let mut binding = Binding::Instance;
    loop {
        if let Some(rest) = signature.strip_prefix("static ") {
            binding = Binding::Static;
            signature = rest;
        } else if let Some(rest) = signature.strip_prefix("private ") {
            visibility = Visibility::Private;
            signature = rest;
        } else if let Some(rest) = signature.strip_prefix("protected ") {
            visibility = Visibility::Protected;
            signature = rest;
        } else {
            break;
        }
    }
    let (name, tail) = signature.split_once('(').expect("a signature");
    let (list, return_type) = tail.rsplit_once(')').expect("a signature");
    let mut method = MethodInfo::new(name);
    class.clone_into(&mut method.class);
    method.visibility = visibility;
    method.binding = binding;
    for spec in list.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (param, optional) = match spec.strip_suffix('=') {
            Some(p) => (p, true),
            None => (spec, false),
        };
        let (ty, name) = match param.rsplit_once(' ') {
            Some((ty, name)) => (Some(ty), name),
            None => (None, param),
        };
        let (name, variadic) = match name.strip_prefix("...") {
            Some(name) => (name, true),
            None => (name, false),
        };
        let mut info = ParameterInfo::new(name);
        if let Some(ty) = ty {
            info = info.typed(ty);
        }
        if optional {
            info = info.optional(Value::Null);
        }
        if variadic {
            info.kind = ParameterKind::Variadic;
        }
        method = method.parameter(info);
    }
    if let Some(ty) = return_type.trim().strip_prefix(':') {
        method = method.returns(ty.trim());
    }
    method
}

/// A property of `class`: `[visibility ][type ]name[ = default]` is not
/// parsed; the name, visibility and type are given.
pub fn declared_property(
    class: &str,
    name: &str,
    visibility: Visibility,
    ty: Option<&str>,
) -> PropertyInfo {
    let mut info = PropertyInfo::new(name).visibility(visibility);
    class.clone_into(&mut info.class);
    if let Some(ty) = ty {
        info = info.typed(ty);
    }
    info
}

/// Declares every recorded class once: in the class table, its
/// attributes, its enum cases, and how to create its objects.
pub fn declare() {
    static DECLARED: LazyLock<()> = LazyLock::new(|| {
        for def in CLASSES.values() {
            register(def);
        }
    });
    LazyLock::force(&DECLARED);
}

/// `new $class(...$arguments)`.
///
/// # Panics
///
/// When the class was not recorded or the constructor throws.
pub fn new(class: &str, arguments: &[Value]) -> Object {
    try_new(class, arguments).unwrap_or_else(|e| panic!("new {class}: {e:?}"))
}

/// `new $class(...$arguments)` as a value.
pub fn value(class: &str, arguments: &[Value]) -> Value {
    Value::Object(new(class, arguments))
}

/// `new $class(...$arguments)`, or what the constructor throws.
pub fn try_new(class: &str, arguments: &[Value]) -> Result<Object, Thrown> {
    let def = def(class);
    let object = def.instantiate();
    if def.info.constructor().is_some() {
        php2rs_rustfony_serializer::php::construct(&object, arguments)?;
    }
    Ok(object)
}

/// `$object->$name` from inside the class (`null` when unset).
pub fn get(object: &Object, name: &str) -> Value {
    object
        .property_store()
        .expect("a declared object")
        .get(name)
        .unwrap_or(Value::Null)
}

/// `$object->$name(...$arguments)` from global scope.
pub fn call(object: &Object, name: &str, arguments: &[Value]) -> Value {
    engine::call(object, name, arguments)
        .unwrap_or_else(|e| panic!("{}::{name}(): {e:?}", object.class()))
}

impl ClassDef {
    /// An object of the class, its constructor not run
    /// (`newInstanceWithoutConstructor()`).
    pub fn instantiate(self: &Arc<Self>) -> Object {
        let def = self.clone();
        Arc::new_cyclic(|me| Declared {
            store: PropertyStore::new(&def.info),
            storage: ArrayObject::default(),
            def,
            me: me.clone(),
        })
    }

    /// The body of `method` as class `declaring` declares it.
    fn body(self: &Arc<Self>, method: &str) -> Option<(Arc<Self>, Body)> {
        let info = self.info.get_method(method)?;
        let declaring = if info.class.eq_ignore_ascii_case(&self.info.name) {
            self.clone()
        } else {
            lookup(&info.class)?
        };
        let body = declaring.bodies.get(&info.name.to_ascii_lowercase())?;
        Some((declaring.clone(), body.clone()))
    }
}

/// An object of a recorded class.
pub struct Declared {
    def: Arc<ClassDef>,
    store: PropertyStore,
    /// The array of a class that extends `ArrayObject`.
    storage: ArrayObject,
    me: Weak<Self>,
}

impl fmt::Debug for Declared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Declared")
            .field("class", &self.def.info.name)
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

/// `$this` inside a method body.
pub struct This<'a> {
    object: Option<&'a Declared>,
    /// The class whose method runs (`self`).
    class: &'a ClassDef,
}

impl This<'_> {
    fn declared(&self) -> &Declared {
        self.object.expect("a method called on an object")
    }

    /// `$this->$name` from inside the class.
    pub fn get(&self, name: &str) -> Result<Value, Thrown> {
        let object = self.declared();
        if let Some(value) = object.store.get(name) {
            return Ok(value);
        }
        let info = &object.def.info;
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

    /// `$this->$name = $value` from inside the class, through the
    /// property's type.
    pub fn set(&self, name: &str, value: Value) -> Result<(), Thrown> {
        let object = self.declared();
        let info = &object.def.info;
        let declared = info
            .properties
            .iter()
            .chain(&info.parent_private_properties)
            .find(|p| p.name == name && !p.is_static());
        let value = match declared.and_then(|p| p.ty.as_ref().map(|ty| (p, ty))) {
            Some((property, ty)) => {
                let parent =
                    lookup(&property.class).and_then(|d| d.info.parent().map(str::to_owned));
                let scope = Scope {
                    declaring_class: &property.class,
                    parent_class: parent.as_deref(),
                    called_class: &info.name,
                };
                match types::coerce(ty, &value, scope) {
                    Ok(value) => value,
                    Err(Ok(thrown)) => return Err(thrown),
                    Err(Err(_)) => {
                        return Err(Thrown::new(
                            "TypeError",
                            format!(
                                "Cannot assign {} to property {}::${name} of type {}",
                                value.value_name(),
                                php2rs_compatibility_tools::value::reflection::display_class_name(
                                    &property.class
                                ),
                                ty.for_messages(scope)
                            ),
                            0,
                        ));
                    }
                }
            }
            None => value,
        };
        object.store.set(name, value);
        Ok(())
    }

    /// `$this`.
    pub fn object(&self) -> Object {
        self.declared().me.upgrade().expect("the object is alive")
    }

    /// `$this->$name(...$arguments)`.
    pub fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let object = self.declared();
        object
            .run(name, arguments)
            .unwrap_or_else(|| Err(undefined(&object.def.info.name, name)))
    }

    /// `parent::$name(...$arguments)`.
    pub fn parent(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let parent = self
            .class
            .info
            .parent()
            .and_then(lookup)
            .unwrap_or_else(|| panic!("{} has no recorded parent", self.class.info.name));
        let Some((declaring, body)) = parent.body(name) else {
            return Err(undefined(&parent.info.name, name));
        };
        run_body(
            self.object,
            &declaring,
            &body,
            parent.info.get_method(name).expect("found above"),
            arguments,
        )
    }
}

fn undefined(class: &str, method: &str) -> Thrown {
    Thrown::new(
        "Error",
        format!(
            "Call to undefined method {}::{method}()",
            php2rs_compatibility_tools::value::reflection::display_class_name(class)
        ),
        0,
    )
}

/// The arguments with the defaults of the parameters they leave out, a
/// variadic parameter's rest as one list.
fn bind(method: &MethodInfo, arguments: &[Value]) -> Vec<Value> {
    let mut bound = Vec::with_capacity(method.parameters.len());
    for (index, parameter) in method.parameters.iter().enumerate() {
        if parameter.kind == ParameterKind::Variadic {
            let collected: Vec<Value> = arguments.iter().skip(index).cloned().collect();
            let names = method
                .name
                .eq_ignore_ascii_case("__construct")
                .then(php2rs_rustfony_serializer::php::take_variadic_names)
                .flatten()
                .unwrap_or_default();
            // the named arguments are the last ones, and keep their names
            let positional = collected.len().saturating_sub(names.len());
            let mut variadic = PhpArray::list(collected.iter().take(positional).cloned());
            for (name, value) in names
                .into_iter()
                .zip(collected.into_iter().skip(positional))
            {
                variadic.insert(name, value);
            }
            bound.push(Value::Array(variadic));
            break;
        }
        bound.push(
            arguments
                .get(index)
                .cloned()
                .or_else(|| parameter.default.clone())
                .unwrap_or(Value::Null),
        );
    }
    bound
}

fn run_body(
    object: Option<&Declared>,
    class: &ClassDef,
    body: &Body,
    method: &MethodInfo,
    arguments: &[Value],
) -> Result<Value, Thrown> {
    let this = This { object, class };
    let bound = bind(method, arguments);
    if method.name.eq_ignore_ascii_case("__construct") {
        for (parameter, value) in method.parameters.iter().zip(&bound) {
            if is_promoted(class, &parameter.name) {
                this.set(&parameter.name, value.clone())?;
            }
        }
    }
    match body {
        Body::Rust(f) => f(&this, &bound),
        Body::Missing => panic!(
            "{}::{}() has no Rust body (tests/declared/bodies.rs)",
            class.info.name, method.name
        ),
        Body::Statements(statements) => {
            let eval = |expr: &Expr| -> Result<Value, Thrown> {
                Ok(match expr {
                    Expr::This(name) => this.get(name)?,
                    Expr::Var(name) if name == "this" => Value::Object(this.object()),
                    Expr::Var(name) => method
                        .parameters
                        .iter()
                        .position(|p| &p.name == name)
                        .and_then(|i| bound.get(i).cloned())
                        .unwrap_or(Value::Null),
                    Expr::Value(value) => value.clone(),
                })
            };
            for statement in statements {
                match statement {
                    Stmt::Return(None) => return Ok(Value::Null),
                    Stmt::Return(Some(expr)) => return eval(expr),
                    Stmt::Assign(name, expr) => this.set(name, eval(expr)?)?,
                    Stmt::Push(name, expr) => {
                        let value = eval(expr)?;
                        let mut list = match this.get(name)? {
                            Value::Array(list) => list,
                            _ => PhpArray::new(),
                        };
                        list.push(value).ok();
                        this.set(name, Value::Array(list))?;
                    }
                    Stmt::Parent(name, arguments) => {
                        let arguments =
                            arguments.iter().map(eval).collect::<Result<Vec<_>, _>>()?;
                        this.parent(name, &arguments)?;
                    }
                }
            }
            Ok(Value::Null)
        }
    }
}

fn is_promoted(class: &ClassDef, property: &str) -> bool {
    class.promoted.iter().any(|p| p == property)
}

impl Declared {
    fn run(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let Some((declaring, body)) = self.def.body(method) else {
            return self.run_array_object(method, arguments);
        };
        let info = self.def.info.get_method(method)?;
        Some(run_body(Some(self), &declaring, &body, info, arguments))
    }

    /// A method that the class has from `ArrayObject`.
    fn run_array_object(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !self.is_a("ArrayObject") {
            return None;
        }
        match method.to_ascii_lowercase().as_str() {
            "__construct" => {
                let entries = arguments
                    .first()
                    .map_or_else(|| Ok(Vec::new()), php2rs_rustfony_serializer::php::iterate);
                Some(entries.and_then(|entries| {
                    for (key, value) in entries {
                        self.storage.offset_set(Some(&key), value).transpose()?;
                    }
                    Ok(Value::Null)
                }))
            }
            "getiterator" => Some(Ok(Value::new_object(
                php2rs_compatibility_tools::value::object::ArrayIterator::new(
                    self.storage.storage(),
                ),
            ))),
            "offsetset" => {
                let offset = arguments.first().filter(|offset| !offset.is_null());
                let value = arguments.get(1).cloned().unwrap_or_default();
                self.storage
                    .offset_set(offset, value)
                    .map(|r| r.map(|()| Value::Null))
            }
            "offsetunset" => self
                .storage
                .offset_unset(arguments.first()?)
                .map(|r| r.map(|()| Value::Null)),
            _ => self.storage.call_method(method, arguments),
        }
    }

    fn is_a(&self, class: &str) -> bool {
        self.def.info.is_a(class)
    }
}

impl PhpObject for Declared {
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

    fn instance_of(&self, class: &str) -> bool {
        self.is_a(class)
    }

    fn methods(&self) -> Vec<String> {
        self.def
            .info
            .methods
            .iter()
            .filter(|m| m.is_public())
            .map(|m| m.name.clone())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.run(name, arguments)
    }

    fn hook(&self, name: &str, value: Option<Value>) -> Option<Result<Value, Thrown>> {
        let kind = if value.is_some() { "set" } else { "get" };
        let key = format!("${name}::{kind}").to_ascii_lowercase();
        let mut class = Some(self.def.clone());
        while let Some(def) = class {
            if let Some(body) = def.bodies.get(&key) {
                let method = signature(&def.info.name, &format!("{kind}(value)"));
                let arguments: Vec<Value> = value.into_iter().collect();
                return Some(run_body(Some(self), &def, body, &method, &arguments));
            }
            class = def.info.parent().and_then(lookup);
        }
        None
    }

    fn to_php_string(&self) -> Option<PhpString> {
        if !self.def.info.has_method("__toString") {
            return None;
        }
        self.run("__toString", &[])
            .and_then(Result::ok)
            .and_then(|v| v.as_string().cloned())
    }

    fn is_stringable(&self) -> bool {
        self.def.info.has_method("__toString")
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        if !self.is_a("JsonSerializable") {
            return None;
        }
        self.run("jsonSerialize", &[])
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

// --- Loading the recording ---

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().map_or_else(String::new, str::to_owned)
}

fn flag(json: &Json, key: &str) -> bool {
    json[key].as_bool().unwrap_or(false)
}

fn list<'a>(json: &'a Json, key: &str) -> &'a [Json] {
    json[key].as_array().map_or(&[], Vec::as_slice)
}

fn decode(json: &Json) -> Value {
    vectors::decode(json).expect("a recorded value")
}

fn declared_type(json: &Json, key: &str) -> Option<ReflectionType> {
    json[key]
        .as_str()
        .map(|ty| ReflectionType::parse(ty).expect("PHP's own type string"))
}

fn visibility(json: &Json, key: &str) -> Option<Visibility> {
    match json[key].as_str()? {
        "private" => Some(Visibility::Private),
        "protected" => Some(Visibility::Protected),
        _ => Some(Visibility::Public),
    }
}

fn parameter(json: &Json) -> ParameterInfo {
    ParameterInfo {
        name: text(json, "name"),
        ty: declared_type(json, "type"),
        kind: if flag(json, "variadic") {
            ParameterKind::Variadic
        } else if flag(json, "optional") {
            ParameterKind::Optional
        } else {
            ParameterKind::Required
        },
        default: json.get("default").map(decode),
    }
}

fn method(json: &Json) -> MethodInfo {
    MethodInfo {
        name: text(json, "name"),
        class: text(json, "class"),
        visibility: visibility(json, "visibility").unwrap_or(Visibility::Public),
        binding: if flag(json, "static") {
            Binding::Static
        } else {
            Binding::Instance
        },
        parameters: list(json, "parameters").iter().map(parameter).collect(),
        return_type: declared_type(json, "return"),
        returns_reference: flag(json, "by_ref"),
    }
}

fn property(json: &Json) -> PropertyInfo {
    PropertyInfo {
        name: text(json, "name"),
        class: text(json, "class"),
        visibility: visibility(json, "visibility").unwrap_or(Visibility::Public),
        set_visibility: visibility(json, "set_visibility"),
        kind: if flag(json, "static") {
            PropertyKind::Static
        } else if flag(json, "readonly") {
            PropertyKind::Readonly
        } else if flag(json, "virtual") {
            PropertyKind::Virtual
        } else {
            PropertyKind::Instance
        },
        hooks: match (flag(json, "get_hook"), !json["set_hook"].is_null()) {
            (true, true) => Hooks::GetAndSet,
            (true, false) => Hooks::Get,
            (false, true) => Hooks::Set,
            (false, false) => Hooks::None,
        },
        ty: declared_type(json, "type"),
        default: json["default"].as_array().map(|_| decode(&json["default"])),
    }
}

fn attributes(json: &Json) -> Vec<Attribute> {
    json["attributes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|a| {
            let name = a[0].as_str().expect("an attribute name");
            let arguments = match decode(&a[1]) {
                Value::Array(arguments) => arguments,
                other => panic!("attribute {name}: arguments {other:?}"),
            };
            Attribute::new(name, arguments)
        })
        .collect()
}

fn doc_comments(json: &Json, key: &str) -> Vec<(String, String)> {
    list(json, key)
        .iter()
        .filter(|m| m["doc"].is_string())
        .map(|m| (text(m, "name"), text(m, "doc")))
        .collect()
}

fn expr(json: &Json) -> Expr {
    match json[0].as_str() {
        Some("this") => Expr::This(json[1].as_str().expect("a name").to_owned()),
        Some("var") => Expr::Var(json[1].as_str().expect("a name").to_owned()),
        Some("value") => Expr::Value(decode(&json[1])),
        other => panic!("expression kind {other:?}"),
    }
}

fn statements(json: &Json) -> Vec<Stmt> {
    json.as_array()
        .expect("statements")
        .iter()
        .map(|s| match s[0].as_str() {
            Some("return") => Stmt::Return((!s[1].is_null()).then(|| expr(&s[1]))),
            Some("assign") => Stmt::Assign(text_at(s, 1), expr(&s[2])),
            Some("push") => Stmt::Push(text_at(s, 1), expr(&s[2])),
            Some("parent") => Stmt::Parent(
                text_at(s, 1),
                s[2].as_array()
                    .expect("arguments")
                    .iter()
                    .map(expr)
                    .collect(),
            ),
            other => panic!("statement kind {other:?}"),
        })
        .collect()
}

fn text_at(json: &Json, index: usize) -> String {
    json[index].as_str().expect("a name").to_owned()
}

/// The directory of the upstream test files.
pub fn upstream_tests() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/symfony/serializer/Tests")
}

fn load() -> HashMap<String, Arc<ClassDef>> {
    let classes = &*RECORDS;
    let rust = bodies::bodies();
    let mut unused: Vec<&String> = rust.keys().collect();
    let by_name = |name: &str| classes.iter().find(|c| c["name"] == name);
    let mut out = HashMap::new();
    for class in classes {
        let name = text(class, "name");
        if RUST_CLASSES.iter().any(|c| name == format!("{TESTS}{c}")) {
            continue;
        }
        let mut info = ClassInfo::new(&name);
        let mut parent = class["parent"].as_str();
        while let Some(parent_name) = parent {
            info.parents.push(parent_name.to_owned());
            let record = by_name(parent_name);
            for p in record.map_or(&[][..], |r| list(r, "properties")) {
                if p["class"] == parent_name && p["visibility"] == "private" {
                    info.parent_private_properties.push(property(p));
                }
            }
            parent = record.and_then(|r| r["parent"].as_str());
        }
        info.interfaces = list(class, "interfaces")
            .iter()
            .filter_map(|i| i.as_str().map(str::to_owned))
            .collect();
        info.methods = list(class, "methods").iter().map(method).collect();
        info.properties = list(class, "properties").iter().map(property).collect();
        // `#[\AllowDynamicProperties]` on the class or a parent.
        let mut ancestor = Some(class);
        while let Some(record) = ancestor {
            if list(record, "attributes")
                .iter()
                .any(|a| a[0] == "AllowDynamicProperties")
            {
                info.dynamic_properties =
                    php2rs_compatibility_tools::value::reflection::DynamicProperties::Attribute;
            }
            ancestor = record["parent"].as_str().and_then(by_name);
        }

        let mut bodies = HashMap::new();
        for m in list(class, "methods") {
            if m["class"] != name.as_str() || flag(m, "abstract") {
                continue;
            }
            let method_name = text(m, "name");
            let lower = method_name.to_ascii_lowercase();
            let rust_key = format!("{}::{lower}", name.to_ascii_lowercase());
            let body = if let Some(f) = rust.get(&rust_key) {
                unused.retain(|k| **k != rust_key);
                Body::Rust(*f)
            } else if m["body"].is_array() {
                Body::Statements(statements(&m["body"]))
            } else {
                Body::Missing
            };
            bodies.insert(lower, body);
        }
        // Property hooks (PHP 8.4): Rust bodies only, under `$name::get`
        // and `$name::set`.
        for p in list(class, "properties") {
            if p["class"] != name.as_str() {
                continue;
            }
            let property = text(p, "name");
            for (kind, present) in [
                ("get", flag(p, "get_hook")),
                ("set", !p["set_hook"].is_null()),
            ] {
                if !present {
                    continue;
                }
                let lower = format!("${property}::{kind}").to_ascii_lowercase();
                let rust_key = format!("{}::{lower}", name.to_ascii_lowercase());
                let body = rust.get(&rust_key).map_or(Body::Missing, |f| {
                    unused.retain(|k| **k != rust_key);
                    Body::Rust(*f)
                });
                bodies.insert(lower, body);
            }
        }
        out.insert(
            key(&name),
            Arc::new(ClassDef {
                info,
                bodies,
                abstract_class: flag(class, "abstract"),
                promoted: list(class, "properties")
                    .iter()
                    .filter(|p| flag(p, "promoted") && p["class"] == name.as_str())
                    .map(|p| text(p, "name"))
                    .collect(),
            }),
        );
    }
    assert!(
        unused.is_empty(),
        "Rust bodies of no recorded method: {unused:?}"
    );
    out
}

/// For a user attribute class that extends one of the component's and
/// whose constructor is `parent::__construct(...)`: what it passes on.
fn declare_attribute_constructor(def: &Arc<ClassDef>) {
    let name = def.info.name.clone();
    let extends_component = def
        .info
        .parents
        .iter()
        .any(|p| p.starts_with("Symfony\\Component\\Serializer\\Attribute\\"));
    let Some(method) = def.info.constructor().filter(|c| c.class == name).cloned() else {
        return;
    };
    let Some(Body::Statements(statements)) = def.bodies.get("__construct").cloned() else {
        return;
    };
    if !extends_component {
        return;
    }
    attribute::declare_constructor(
        &name,
        Arc::new(move |arguments| {
            let positional: Vec<Value> = arguments.values().cloned().collect();
            let bound = bind(&method, &positional);
            for statement in &statements {
                if let Stmt::Parent(called, exprs) = statement
                    && called.eq_ignore_ascii_case("__construct")
                {
                    let values = exprs.iter().map(|e| match e {
                        Expr::Value(v) => v.clone(),
                        Expr::Var(var) => method
                            .parameters
                            .iter()
                            .position(|p| &p.name == var)
                            .and_then(|i| bound.get(i).cloned())
                            .unwrap_or(Value::Null),
                        Expr::This(_) => Value::Null,
                    });
                    return Ok(PhpArray::list(values));
                }
            }
            Ok(PhpArray::new())
        }),
    );
}

/// The recorded JSON of every class, parsed once.
static RECORDS: LazyLock<Vec<Json>> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/fixtures.json")).expect("valid JSON"));

fn register(def: &Arc<ClassDef>) {
    let name = def.info.name.as_str();
    let class = RECORDS
        .iter()
        .find(|c| c["name"] == name)
        .expect("a recorded class");
    let file_name = upstream_tests().join(text(class, "file"));
    let contents = std::fs::read_to_string(&file_name).unwrap_or_default();
    let kind = match class["kind"].as_str() {
        Some("interface") => ClassKind::Interface,
        Some("trait") => ClassKind::Trait,
        Some("enum") => ClassKind::Enum {
            backing: class["backing"]
                .as_str()
                .map(|b| TypeIdentifier::from_value(b).expect("int or string")),
        },
        _ => ClassKind::Class,
    };
    let source = ClassSource {
        uses: collect_uses(&contents),
        file_name: Some(file_name.to_string_lossy().into_owned()),
        traits: list(class, "traits")
            .iter()
            .filter_map(|t| t.as_str().map(str::to_owned))
            .collect(),
        doc_comment: class["doc"].as_str().map(str::to_owned),
        method_doc_comments: doc_comments(class, "methods"),
        property_doc_comments: doc_comments(class, "properties"),
        property_attributes: list(class, "properties")
            .iter()
            .flat_map(|p| attributes(p).into_iter().map(|a| (text(p, "name"), a)))
            .map(|(property, attribute)| {
                (
                    property,
                    AttributeSource {
                        name: attribute.name,
                        arguments: attribute.arguments,
                    },
                )
            })
            .collect(),
        trait_use_doc_comments: list(class, "trait_use_docs")
            .iter()
            .filter_map(|d| d.as_str().map(str::to_owned))
            .collect(),
        promoted_properties: list(class, "properties")
            .iter()
            .filter(|p| flag(p, "promoted"))
            .map(|p| text(p, "name"))
            .collect(),
        is_abstract: def.abstract_class,
        set_hooks: list(class, "properties")
            .iter()
            .filter(|p| p["class"] == name)
            .filter_map(|p| {
                let parameters = p["set_hook"].as_array()?;
                let property_name = text(p, "name");
                Some((
                    property_name.clone(),
                    MethodInfo {
                        name: format!("${property_name}::set"),
                        class: name.to_owned(),
                        parameters: parameters.iter().map(parameter).collect(),
                        ..MethodInfo::new("set")
                    },
                ))
            })
            .collect(),
        constants: list(class, "constants")
            .iter()
            .filter(|c| c[1][0] != "unsupported")
            .map(|c| {
                (
                    c[0].as_str().expect("a constant name").to_owned(),
                    decode(&c[1]),
                )
            })
            .collect(),
        ..ClassSource::default()
    };
    if matches!(kind, ClassKind::Enum { .. }) {
        let cases: Vec<(String, Option<Value>)> = list(class, "cases")
            .iter()
            .map(|c| {
                (
                    c[0].as_str().expect("a case name").to_owned(),
                    (!c[1].is_null()).then(|| decode(&c[1])),
                )
            })
            .collect();
        let interfaces: Vec<&str> = def.info.interfaces.iter().map(String::as_str).collect();
        php2rs_rustfony_serializer::php::register_enum(name, &cases, &interfaces);
    }
    class_table::declare_with_source(def.info.clone(), kind, source);
    attribute::declare(
        name,
        ClassAttributes {
            class: attributes(class),
            properties: list(class, "properties")
                .iter()
                .filter(|p| p["class"] == name)
                .map(|p| (text(p, "name"), attributes(p)))
                .collect(),
            methods: list(class, "methods")
                .iter()
                .filter(|m| m["class"] == name)
                .map(|m| (text(m, "name"), attributes(m)))
                .collect(),
        },
    );
    declare_attribute_constructor(def);
    // static methods written in Rust: `Class::method()` through the
    // serializer's static-call table
    for method in def.info.methods.iter().filter(|m| m.is_static()) {
        let key = method.name.to_ascii_lowercase();
        if matches!(def.bodies.get(&key), Some(Body::Rust(_))) {
            let def = def.clone();
            let method = method.clone();
            php2rs_rustfony_serializer::php::register_static_method(
                name,
                &method.name.clone(),
                Arc::new(move |arguments: &[Value]| {
                    let body = def.bodies.get(&key).expect("a Rust body");
                    run_body(None, &def, body, &method, arguments)
                }),
            );
        }
    }
    if kind == ClassKind::Class {
        let def = def.clone();
        php2rs_rustfony_serializer::php::register_class(name, Arc::new(move || def.instantiate()));
    }
}

#[test]
fn every_recorded_class_is_declared() {
    declare();
    for def in CLASSES.values() {
        assert!(
            class_table::get(&def.info.name).is_some(),
            "{} is declared",
            def.info.name
        );
    }
}

/// PHPUnit's `assertEquals()`: arrays by key in any order, objects by
/// class and every property (private ones included), scalars loosely.
pub fn equals(expected: &Value, actual: &Value) -> bool {
    fn all_properties(object: &Object) -> PhpArray {
        object
            .property_store()
            .map_or_else(|| object.properties(), PropertyStore::to_array)
    }
    fn walk(expected: &Value, actual: &Value, seen: &mut Vec<(usize, usize)>) -> bool {
        match (expected, actual) {
            (Value::Array(e), Value::Array(a)) => {
                e.len() == a.len()
                    && e.iter()
                        .all(|(k, v)| a.get(k).is_some_and(|w| walk(v, w, seen)))
            }
            (Value::Object(e), Value::Object(a)) => {
                let pair = (
                    Arc::as_ptr(e).cast::<()>() as usize,
                    Arc::as_ptr(a).cast::<()>() as usize,
                );
                if pair.0 == pair.1 || seen.contains(&pair) {
                    return true;
                }
                if e.class() != a.class() {
                    return false;
                }
                if e.property_store().is_none() && a.property_store().is_none() {
                    return vectors::phpunit_equals(expected, actual);
                }
                seen.push(pair);
                walk(
                    &Value::Array(all_properties(e)),
                    &Value::Array(all_properties(a)),
                    seen,
                )
            }
            _ => vectors::phpunit_equals(expected, actual),
        }
    }
    walk(expected, actual, &mut Vec::new())
}

/// `$this->assertEquals($expected, $actual)`.
#[track_caller]
pub fn assert_equals(expected: impl Into<Value>, actual: &Value) {
    let expected = expected.into();
    assert!(
        equals(&expected, actual),
        "assertEquals failed\nexpected: {expected:#?}\n  actual: {actual:#?}"
    );
}
