//! The upstream fixture classes as Rust objects: each PHP class is a
//! [`ClassDef`], its declaration as PHP reflects it (recorded by
//! `oracle/recorders/validator_fixtures.php` into
//! `tests/data/fixtures.json`, and declared in the class table) with a
//! Rust body for each method that does something.
//!
//! Upstream: none

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, Hooks, MethodInfo, ParameterInfo, ParameterKind, PropertyInfo,
    PropertyKind, PropertyStore, Type as ReflectionType, Visibility, engine,
};
use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value, ops, vectors,
};
use php2rs_rustfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};
use serde_json::Value as Json;
use symfony_type_info::TypeIdentifier;
use symfony_type_info::class_table::{self, ClassKind};

/// The namespace of the fixtures.
pub const FIXTURES: &str = "Symfony\\Component\\Validator\\Tests\\Fixtures\\";

/// The fully qualified name of fixture class `name` (`Entity::class`).
pub fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
}

static DECLARED: Once = Once::new();

/// Declares the fixture classes once.
pub fn declare_fixtures() {
    DECLARED.call_once(declare);
}

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().map_or_else(String::new, str::to_owned)
}

fn flag(json: &Json, key: &str) -> bool {
    json[key].as_bool().unwrap_or(false)
}

fn list<'a>(json: &'a Json, key: &str) -> &'a [Json] {
    json[key].as_array().map_or(&[], Vec::as_slice)
}

#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
fn declared_type(json: &Json, key: &str) -> Option<ReflectionType> {
    json[key]
        .as_str()
        .map(|ty| ReflectionType::parse(ty).expect("PHP's own type string"))
}

fn visibility(json: &Json, key: &str) -> Visibility {
    match json[key].as_str() {
        Some("private") => Visibility::Private,
        Some("protected") => Visibility::Protected,
        _ => Visibility::Public,
    }
}

#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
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
        default: json
            .get("default")
            .map(|d| vectors::decode(d).expect("a recorded value")),
    }
}

fn method(json: &Json) -> MethodInfo {
    MethodInfo {
        name: text(json, "name"),
        class: text(json, "class"),
        visibility: visibility(json, "visibility"),
        binding: if flag(json, "static") {
            Binding::Static
        } else {
            Binding::Instance
        },
        parameters: list(json, "parameters").iter().map(parameter).collect(),
        return_type: declared_type(json, "return"),
        returns_reference: false,
    }
}

#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
fn property(json: &Json) -> PropertyInfo {
    PropertyInfo {
        name: text(json, "name"),
        class: text(json, "class"),
        visibility: visibility(json, "visibility"),
        set_visibility: None,
        kind: if flag(json, "static") {
            PropertyKind::Static
        } else if flag(json, "readonly") {
            PropertyKind::Readonly
        } else if flag(json, "virtual") {
            PropertyKind::Virtual
        } else {
            PropertyKind::Instance
        },
        hooks: match (flag(json, "get_hook"), flag(json, "set_hook")) {
            (true, true) => Hooks::GetAndSet,
            (true, false) => Hooks::Get,
            (false, true) => Hooks::Set,
            (false, false) => Hooks::None,
        },
        ty: declared_type(json, "type"),
        default: json["default"]
            .as_array()
            .map(|_| vectors::decode(&json["default"]).expect("a recorded value")),
    }
}

#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
fn declare() {
    let classes: Vec<Json> =
        serde_json::from_str(include_str!("data/fixtures.json")).expect("valid JSON");
    let by_name = |name: &str| classes.iter().find(|c| c["name"] == name);
    crate::fixtures::register_constraints();

    for class in &classes {
        let name = text(class, "name");
        let mut info = ClassInfo::new(&name);
        let mut parent = class["parent"].as_str();
        while let Some(parent_name) = parent {
            info.parents.push(parent_name.to_owned());
            let record = by_name(parent_name);
            // A parent's own private properties: its objects hold them.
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
        class_table::declare(info, kind);
        attribute::declare(&name, attributes(&class["attributes"]));
    }

    // The component's own interfaces that the fixtures implement, as
    // PHP's autoloader finds them.
    for class in &classes {
        for interface in list(class, "interfaces").iter().filter_map(Json::as_str) {
            if interface.starts_with("Symfony\\Component\\Validator\\")
                && !class_table::exists(interface)
            {
                class_table::declare_interface(interface, &[]);
            }
        }
    }
}

/// A recorded attribute argument (`oracle/recorders/lib/attributes.php`).
#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
fn argument(json: &Json) -> Argument {
    match json[0].as_str() {
        Some("new") => Argument::New(text_at(json, 1), arguments(&json[2])),
        Some("array") => Argument::Array(
            list_at(json, 1)
                .iter()
                .map(|pair| {
                    let key = match vectors::decode(&pair[0]).expect("a recorded key") {
                        Value::Int(i) => Key::Int(i),
                        other => Key::from(other.to_php_string().unwrap_or_default()),
                    };
                    (key, argument(&pair[1]))
                })
                .collect(),
        ),
        _ => Argument::Value(vectors::decode(json).expect("a recorded value")),
    }
}

fn text_at(json: &Json, index: usize) -> String {
    json[index].as_str().map_or_else(String::new, str::to_owned)
}

fn list_at(json: &Json, index: usize) -> &[Json] {
    json[index].as_array().map_or(&[], Vec::as_slice)
}

/// Recorded arguments: an integer key is positional, a string key named.
#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
fn arguments(json: &Json) -> Vec<(Option<String>, Argument)> {
    json.as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|pair| {
            let name = match vectors::decode(&pair[0]).expect("a recorded key") {
                Value::String(name) => Some(name.to_string_lossy().into_owned()),
                _ => None,
            };
            (name, argument(&pair[1]))
        })
        .collect()
}

fn attribute_list(json: &Json) -> Vec<Attribute> {
    json.as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|a| Attribute {
            name: text(a, "name"),
            arguments: arguments(&a["arguments"]),
        })
        .collect()
}

fn members(json: &Json) -> Vec<(String, Vec<Attribute>)> {
    json.as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|m| (text_at(m, 0), attribute_list(&m[1])))
        .collect()
}

/// The recorded attributes of a class.
fn attributes(json: &Json) -> ClassAttributes {
    ClassAttributes {
        class: attribute_list(&json["class"]),
        properties: members(&json["properties"]),
        methods: members(&json["methods"]),
    }
}

/// The declaration of a declared fixture class.
#[expect(
    clippy::expect_used,
    reason = "a fixture that is not declared fails the test"
)]
pub fn declared(class: &str) -> ClassInfo {
    declare_fixtures();
    class_table::get(class)
        .expect("a declared fixture class")
        .info
        .clone()
}

/// A method body: `$this` and the arguments.
pub type Body = Arc<dyn Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> + Send + Sync>;

/// A PHP class: its declaration and its method bodies.
#[derive(Clone)]
pub struct ClassDef {
    pub info: ClassInfo,
    bodies: HashMap<String, Body>,
    get_hooks: HashMap<String, Body>,
}

impl fmt::Debug for ClassDef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClassDef")
            .field("info", &self.info.name)
            .finish_non_exhaustive()
    }
}

impl ClassDef {
    /// The declared class `class`, without bodies yet.
    pub fn of(class: &str) -> Self {
        Self {
            info: declared(class),
            bodies: HashMap::new(),
            get_hooks: HashMap::new(),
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

    /// `new Class(...$args)`.
    pub fn new_object(&self, args: &[Value]) -> Result<Object, Thrown> {
        let def = Arc::new(self.clone());
        let fixture = Arc::new(Fixture {
            store: PropertyStore::new(&def.info),
            def,
        });
        if let Some(result) = fixture.run("__construct", args) {
            result?;
        }
        Ok(fixture)
    }

    /// `new Class(...$args)` as a value.
    pub fn value(&self, args: &[Value]) -> Result<Value, Thrown> {
        self.new_object(args).map(Value::Object)
    }
}

/// An object of a [`ClassDef`].
pub struct Fixture {
    def: Arc<ClassDef>,
    store: PropertyStore,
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

    /// `unset($this->$name)` from inside the class.
    pub fn unset(&self, name: &str) {
        self.0.store.unset(name);
    }
}

impl PhpObject for Fixture {
    fn class(&self) -> &str {
        &self.def.info.name
    }

    fn properties(&self) -> PhpArray {
        engine::public_properties(&self.def.info, &self.store)
    }

    fn instance_of(&self, class: &str) -> bool {
        class_table::is_a(&self.def.info.name, class)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.def.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    /// The public methods, which `is_callable([$object, $name])` sees.
    fn methods(&self) -> Vec<String> {
        self.def
            .info
            .methods
            .iter()
            .filter(|m| m.visibility == Visibility::Public)
            .map(|m| m.name.clone())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if let Some(result) = self.run(name, arguments) {
            return Some(result);
        }
        // A declared method without a body returns null.
        self.def.info.get_method(name).map(|_| Ok(Value::Null))
    }

    fn hook(&self, name: &str, value: Option<Value>) -> Option<Result<Value, Thrown>> {
        if value.is_some() {
            return None;
        }
        let body = self.def.get_hooks.get(name)?;
        Some(body(&This(self), &[]))
    }

    /// `(string) $object` of a class with a `__toString()` body.
    fn to_php_string(&self) -> Option<PhpString> {
        match self.run("__toString", &[])? {
            Ok(Value::String(text)) => Some(text),
            _ => None,
        }
    }

    /// `$a <=> $b` of two objects of one class: PHP compares all their
    /// properties, the non-public ones too.
    fn compare_to(&self, other: &dyn PhpObject) -> Option<Ordering> {
        let store = other.property_store()?;
        (other.class() == self.class()).then(|| {
            ops::compare(
                &Value::Array(self.store.to_array()),
                &Value::Array(store.to_array()),
            )
        })
    }
}

/// `return $this->$property;`
pub fn getter(property: &'static str) -> impl Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> {
    move |this, _| this.get(property)
}

/// `return $value;`
pub fn returns(value: &'static str) -> impl Fn(&This<'_>, &[Value]) -> Result<Value, Thrown> {
    move |_, _| Ok(Value::string(value))
}

/// The first argument, `null` when none was given.
pub fn first(args: &[Value]) -> Value {
    args.first().cloned().unwrap_or_default()
}

/// `Fixtures/NestedAttribute/Entity.php`.
pub fn entity() -> ClassDef {
    ClassDef::of(&fixture("NestedAttribute\\Entity"))
        .body("__construct", |this, args| {
            this.set("internal", first(args));
            Ok(Value::Null)
        })
        .body("getFirstName", getter("firstName"))
        .body("getInternal", |this, _| {
            let internal = this.get("internal")?;
            let text = internal.to_php_string().unwrap_or_default();
            Ok(Value::string(format!(
                "{} from getter",
                text.to_string_lossy()
            )))
        })
        .body("setLastName", |this, args| {
            this.set("lastName", first(args));
            Ok(Value::Null)
        })
        .body("getLastName", getter("lastName"))
        .body("isValid", returns("valid"))
        .body("hasPermissions", returns("permissions"))
        .body("getData", returns("Overridden data"))
        .body("getChildA", getter("childA"))
        .body("setChildA", |this, args| {
            this.set("childA", first(args));
            Ok(Value::Null)
        })
        .body("getChildB", getter("childB"))
        .body("setChildB", |this, args| {
            this.set("childB", first(args));
            Ok(Value::Null)
        })
        .body("getReference", getter("reference"))
}

/// `Fixtures/Entity_74.php`.
pub fn entity_74() -> ClassDef {
    ClassDef::of(&fixture("Entity_74"))
}

/// `Fixtures/Entity_74_Proxy.php`: the constructor unsets
/// `$uninitialized`, and `__get()` returns 42.
pub fn entity_74_proxy() -> ClassDef {
    ClassDef::of(&fixture("Entity_74_Proxy"))
        .body("__construct", |this, _| {
            this.unset("uninitialized");
            Ok(Value::Null)
        })
        .body("__get", |_, _| Ok(Value::Int(42)))
}

/// `Fixtures/EntityWithHook.php`.
pub fn entity_with_hook() -> ClassDef {
    ClassDef::of(&fixture("EntityWithHook"))
        .get_hook("withHook", |this, _| {
            // $this->withHook ??= strtolower($this->name);
            if let Some(value) = this.0.store.get("withHook") {
                return Ok(value);
            }
            let name = this.get("name")?;
            let lower = name
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().to_ascii_lowercase());
            this.set("withHook", Value::string(lower.clone()));
            Ok(Value::string(lower))
        })
        .get_hook("withHookOnSelf", |this, _| {
            // strtolower($this->withHookOnSelf)
            let value = this.get("withHookOnSelf")?;
            Ok(Value::string(
                value
                    .to_php_string()
                    .map_or_else(String::new, |s| s.to_string_lossy().to_ascii_lowercase()),
            ))
        })
}

/// `Fixtures/Reference.php`.
pub fn reference() -> ClassDef {
    ClassDef::of(&fixture("Reference"))
        .body("setPrivateValue", |this, args| {
            this.set("privateValue", first(args));
            Ok(Value::Null)
        })
        .body("getPrivateValue", getter("privateValue"))
}

/// `Fixtures/CascadedChild.php`.
pub fn cascaded_child() -> ClassDef {
    ClassDef::of(&fixture("CascadedChild"))
}

/// `Fixtures/CascadingEntity.php`.
pub fn cascading_entity() -> ClassDef {
    ClassDef::of(&fixture("CascadingEntity"))
}

/// `Fixtures/NestedAttribute/EntityParent.php`.
pub fn entity_parent() -> ClassDef {
    ClassDef::of(&fixture("NestedAttribute\\EntityParent"))
        .body("getData", returns("Data"))
        .body("getChild", getter("child"))
}

/// `Fixtures/NestedAttribute/GroupSequenceProviderEntity.php`.
pub fn group_sequence_provider_entity() -> ClassDef {
    ClassDef::of(&fixture("NestedAttribute\\GroupSequenceProviderEntity"))
        .body("__construct", |this, args| {
            this.set("sequence", first(args));
            Ok(Value::Null)
        })
        .body("getGroupSequence", getter("sequence"))
}

/// `Fixtures/EntityWithGroupedConstraintOnMethods.php`.
pub fn entity_with_grouped_constraint_on_methods() -> ClassDef {
    ClassDef::of(&fixture("EntityWithGroupedConstraintOnMethods"))
        .body("isValidInFoo", |_, _| Ok(Value::Bool(false)))
        .body("getBar", |_, _| {
            Err(Thrown::new("Exception", "Should not be called", 0))
        })
}
