//! The classes symfony/object-mapper's tests declare (`Tests/Fixtures`),
//! declared in the mapper's class runtime as PHP reflects them, with
//! their attributes and method bodies.
//!
//! `oracle/recorders/object_mapper_fixtures.php` records the classes into
//! `tests/data/fixtures.json`. A method body made of plain statements is
//! recorded as those statements and runs as they say; the other bodies
//! are Rust functions in [`crate::bodies`].
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::args::{self, Parameter};
use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, Hooks, MethodInfo, ParameterInfo, ParameterKind, PropertyInfo,
    PropertyKind, PropertyStore, Type as ReflectionType, Visibility, engine,
};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value, vectors};
use php2rs_rustfony_object_mapper::condition::{
    ClassRule, ClassRuleList, IsNotNull, SourceClass, TargetClass,
};
use php2rs_rustfony_object_mapper::php::{
    self, Attribute, Attributes, Body, Expr, Stmt, UserClass,
};
use php2rs_rustfony_object_mapper::transform::MapCollection;
use serde_json::Value as Json;

/// The namespace of `Tests/Fixtures`.
pub const FIXTURES: &str = "Symfony\\Component\\ObjectMapper\\Tests\\Fixtures\\";

/// `Tests\Fixtures\$name::class`.
pub fn fixture(name: &str) -> String {
    format!("{FIXTURES}{name}")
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
        // a new object for each call: `object_defaults()`
        default: json
            .get("default")
            .map(|default| match default[0].as_str() {
                Some("object") => Value::Null,
                _ => decode(default),
            }),
    }
}

/// The class of the object that is the default value of each constructor
/// parameter of `class` (`new Tag()`), `None` for any other default.
fn object_defaults(class: &str) -> Vec<Option<&'static str>> {
    static DEFAULTS: LazyLock<HashMap<String, Vec<Option<&str>>>> = LazyLock::new(|| {
        let mut defaults = HashMap::new();
        for record in RECORDS.iter() {
            for method in list(record, "methods") {
                if method["name"] != "__construct" || method["class"] != record["name"] {
                    continue;
                }
                let classes: Vec<Option<&str>> = list(method, "parameters")
                    .iter()
                    .map(|p| {
                        p["default"][1]
                            .as_str()
                            .filter(|_| p["default"][0] == "object")
                    })
                    .collect();
                if classes.iter().any(Option::is_some) {
                    defaults.insert(text(record, "name"), classes);
                }
            }
        }
        defaults
    });
    DEFAULTS.get(class).cloned().unwrap_or_default()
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
        hooks: match (flag(json, "get_hook"), json["set_hook"].is_array()) {
            (false, false) => Hooks::None,
            (true, false) => Hooks::Get,
            (false, true) => Hooks::Set,
            (true, true) => Hooks::GetAndSet,
        },
        ty: declared_type(json, "type"),
        default: json["default"].as_array().map(|_| decode(&json["default"])),
    }
}

/// The value of a recorded attribute argument: an object among them is
/// built again from the properties it held.
fn attribute_value(json: &Json) -> Value {
    match json[0].as_str() {
        Some("array") => {
            let mut array = PhpArray::new();
            for pair in json[1].as_array().expect("pairs") {
                let key = Key::from_value(&decode(&pair[0])).expect("an array key");
                array.insert(key, attribute_value(&pair[1]));
            }
            Value::Array(array)
        }
        Some("object") => {
            let class = json[1].as_str().expect("a class name");
            let mut properties = HashMap::new();
            for pair in json[2].as_array().expect("pairs") {
                let name = decode(&pair[0])
                    .to_php_string()
                    .expect("a property name")
                    .to_string_lossy()
                    .into_owned();
                properties.insert(name, attribute_value(&pair[1]));
            }
            let at = |name: &str| properties.get(name).cloned().unwrap_or(Value::Null);
            let names = |name: &str| match at(name) {
                Value::Array(list) => list
                    .values()
                    .map(|v| {
                        v.to_php_string()
                            .expect("a class name")
                            .to_string_lossy()
                            .into_owned()
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let short = class.rsplit('\\').next().unwrap_or(class);
            match short {
                "TargetClass" => Value::new_object(TargetClass::new(&at("targets"))),
                "SourceClass" => Value::new_object(SourceClass::new(&at("sources"))),
                "IsNotNull" => Value::new_object(IsNotNull),
                "ClassRule" => Value::new_object(
                    ClassRule::new(names("sources"), names("targets")).expect("a valid rule"),
                ),
                "ClassRuleList" => {
                    let rules = match at("rules") {
                        Value::Array(list) => list.values().cloned().collect(),
                        _ => Vec::new(),
                    };
                    Value::new_object(ClassRuleList::new(rules).expect("rules"))
                }
                "MapCollection" => {
                    let target = at("targetClass");
                    let target = target.to_php_string().filter(|_| !target.is_null());
                    Value::new_object(MapCollection::new(
                        None,
                        target.map(|t| t.to_string_lossy().into_owned()).as_deref(),
                    ))
                }
                other => panic!("attribute argument object {other}"),
            }
        }
        _ => decode(json),
    }
}

fn attributes(json: &Json) -> Vec<Attribute> {
    json["attributes"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|a| {
            let name = a[0].as_str().expect("an attribute name");
            let arguments = match attribute_value(&a[1]) {
                Value::Array(arguments) => arguments,
                other => panic!("attribute {name}: arguments {other:?}"),
            };
            Attribute::new(name, arguments)
        })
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

fn text_at(json: &Json, index: usize) -> String {
    json[index].as_str().expect("a name").to_owned()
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

/// The recorded JSON of every class, parsed once.
static RECORDS: LazyLock<Vec<Json>> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/fixtures.json")).expect("valid JSON"));

fn load(
    class: &Json,
    rust: &HashMap<String, Body>,
    by_name: &dyn Fn(&str) -> Option<&'static Json>,
) -> UserClass {
    let name = text(class, "name");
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
        if record.is_none() && parent_name.eq_ignore_ascii_case("stdClass") {
            info.dynamic_properties =
                php2rs_compatibility_tools::value::reflection::DynamicProperties::Internal;
        }
        parent = record.and_then(|r| r["parent"].as_str());
    }
    info.interfaces = list(class, "interfaces")
        .iter()
        .filter_map(|i| i.as_str().map(str::to_owned))
        .collect();
    info.methods = list(class, "methods").iter().map(method).collect();
    info.properties = list(class, "properties").iter().map(property).collect();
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
    let promoted: Vec<String> = list(class, "properties")
        .iter()
        .filter(|p| flag(p, "promoted") && p["class"] == name.as_str())
        .map(|p| text(p, "name"))
        .collect();
    let promoted: Vec<&str> = promoted.iter().map(String::as_str).collect();
    let mut user = UserClass::new(info)
        .promoted(&promoted)
        .attributes(Attributes {
            class: attributes(class),
            properties: list(class, "properties")
                .iter()
                .filter(|p| p["class"] == name.as_str())
                .map(|p| (text(p, "name"), attributes(p)))
                .collect(),
            methods: list(class, "methods")
                .iter()
                .filter(|m| m["class"] == name.as_str())
                .map(|m| (text(m, "name"), attributes(m)))
                .collect(),
        });
    match class["kind"].as_str() {
        Some("interface" | "trait") => user = user.interface(),
        _ if flag(class, "abstract") => user = user.abstract_class(),
        _ => {}
    }
    for m in list(class, "methods") {
        if m["class"] != name.as_str() || flag(m, "abstract") {
            continue;
        }
        let method_name = text(m, "name");
        let rust_key = format!(
            "{}::{}",
            name.to_ascii_lowercase(),
            method_name.to_ascii_lowercase()
        );
        let body = if let Some(body) = rust.get(&rust_key) {
            body.clone()
        } else if m["body"].is_array() {
            Body::Statements(statements(&m["body"]))
        } else {
            let label = format!("{name}::{method_name}()");
            Body::rust(move |_, _| {
                Err(Thrown::new("Error", format!("{label} has no Rust body"), 0))
            })
        };
        user = user.body(&method_name, body);
    }
    for p in list(class, "properties") {
        if p["class"] != name.as_str() {
            continue;
        }
        let property_name = text(p, "name");
        let hooks = [
            ("get", flag(p, "get_hook")),
            ("set", p["set_hook"].is_array()),
        ];
        for (hook, _) in hooks.iter().filter(|(_, declared)| *declared) {
            let label = format!("{name}::${property_name}::{hook}");
            let body = rust
                .get(&label.to_ascii_lowercase())
                .unwrap_or_else(|| panic!("{label} has no Rust body"));
            user = user.hook(&property_name, *hook == "set", body.clone());
        }
    }
    user
}

/// PHP's own classes that fixtures extend: their constructor accepts its
/// arguments and does nothing.
fn internal_classes() -> impl Iterator<Item = UserClass> {
    [
        (
            "ArrayObject",
            [
                ("array", "object|array", Value::Array(PhpArray::new())),
                ("flags", "int", Value::Int(0)),
            ],
        ),
        (
            "DateTimeImmutable",
            [
                ("datetime", "string", Value::string("now")),
                ("timezone", "?DateTimeZone", Value::Null),
            ],
        ),
    ]
    .into_iter()
    .map(|(name, parameters)| {
        let mut info = ClassInfo::new(name).internal();
        let parameters = parameters
            .into_iter()
            .map(|(parameter, ty, default)| ParameterInfo {
                kind: ParameterKind::Optional,
                default: Some(default),
                ..parameter_info(parameter, Some(ty))
            })
            .collect();
        info.methods = vec![method_info(name, "__construct", parameters)];
        UserClass::new(info).body("__construct", Body::rust(|_, _| Ok(Value::Null)))
    })
}

/// Declares every recorded class once.
pub fn declare() {
    static DECLARED: LazyLock<()> = LazyLock::new(|| {
        let records: &'static [Json] = RECORDS.as_slice();
        let by_name = |name: &str| records.iter().find(|c| c["name"] == name);
        let rust = crate::bodies::bodies();
        for record in records.iter().filter(|c| c["kind"] == "enum") {
            let cases: Vec<(String, Option<Value>)> = list(record, "cases")
                .iter()
                .map(|c| (text_at(c, 0), (!c[1].is_null()).then(|| decode(&c[1]))))
                .collect();
            php::declare_enum(&text(record, "name"), &cases);
        }
        for class in internal_classes() {
            php::declare(class);
        }
        for class in records.iter().filter(|c| c["kind"] != "enum") {
            php::declare(load(class, &rust, &by_name));
        }
        let names: Vec<String> = records
            .iter()
            .map(|c| text(c, "name").to_ascii_lowercase())
            .collect();
        let unused: Vec<&String> = rust
            .keys()
            .filter(|k| !names.iter().any(|n| k.starts_with(&format!("{n}::"))))
            .collect();
        assert!(
            unused.is_empty(),
            "Rust bodies of no recorded class: {unused:?}"
        );
    });
    LazyLock::force(&DECLARED);
}

/// Defines a class the recording does not have (an anonymous class of a
/// test).
pub fn define(class: UserClass) -> Arc<UserClass> {
    declare();
    php::declare(class)
}

/// The name PHP gives an anonymous class declared in the test file at
/// `line`.
pub fn anonymous(line: u32) -> String {
    anonymous_in("ObjectMapperTest", line)
}

/// The name of an anonymous class of the test class `test`.
pub fn anonymous_in(test: &str, line: u32) -> String {
    format!("class@anonymous\0/work/upstream/symfony/object-mapper/Tests/{test}.php:{line}$0")
}

// --- PHP operations for tests and bodies ---

/// `new $class(...$arguments)`, or what the constructor throws.
pub fn try_new(class: &str, arguments: &[Value]) -> Result<Object, Thrown> {
    declare();
    let object = php::new_instance_without_constructor(class)?;
    if object
        .class_info()
        .is_some_and(|i| i.constructor().is_some())
    {
        let mut arguments = arguments.to_vec();
        for (index, default) in object_defaults(class).into_iter().enumerate() {
            if index < arguments.len() {
                continue;
            }
            let argument = match default {
                Some(class) => Value::Object(try_new(class, &[])?),
                None => php::class_info(class)
                    .and_then(|i| i.constructor()?.parameters.get(index)?.default.clone())
                    .unwrap_or_default(),
            };
            arguments.push(argument);
        }
        engine::call(&object, "__construct", &arguments)?;
    }
    Ok(object)
}

/// `$enum::$name`.
#[track_caller]
pub fn case(enum_: &str, name: &str) -> Value {
    declare();
    php::enum_cases(&fixture(enum_))
        .unwrap_or_default()
        .iter()
        .find(|case| get(case, "name").identical(&Value::string(name)))
        .map_or_else(
            || panic!("{enum_}::{name}"),
            |case| Value::Object(Arc::clone(case)),
        )
}

/// `new $class(...$arguments)`.
#[track_caller]
pub fn new(class: &str, arguments: &[Value]) -> Object {
    try_new(class, arguments).unwrap_or_else(|e| panic!("new {class}: {e:?}"))
}

/// `new $class(...$arguments)` as a value.
#[track_caller]
pub fn value(class: &str, arguments: &[Value]) -> Value {
    Value::Object(new(class, arguments))
}

/// `new $class(name: $value, ...)`: named arguments.
#[track_caller]
pub fn new_named(class: &str, named: &[(&str, Value)]) -> Object {
    declare();
    let info = php::class_info(class).unwrap_or_else(|| panic!("class {class}"));
    let constructor = info.constructor().expect("a constructor");
    let parameters: Vec<Parameter> = constructor
        .parameters
        .iter()
        .map(|p| match &p.default {
            Some(default) if p.kind == ParameterKind::Optional => {
                Parameter::optional(&p.name, default.clone())
            }
            _ => Parameter::required(&p.name),
        })
        .collect();
    let mut arguments = PhpArray::new();
    for (name, value) in named {
        arguments.insert(*name, value.clone());
    }
    let positional = args::bind(&format!("{class}::__construct"), &parameters, &arguments)
        .unwrap_or_else(|e| panic!("new {class}: {e:?}"));
    new(class, &positional)
}

/// `$object->$name` from global scope.
#[track_caller]
pub fn get(object: &Object, name: &str) -> Value {
    engine::read_property(object, name)
        .unwrap_or_else(|e| panic!("{}->{name}: {e:?}", object.class()))
}

/// `$value->$name` for a value holding an object.
#[track_caller]
pub fn get_value(value: &Value, name: &str) -> Value {
    get(value.as_object().expect("an object"), name)
}

/// `$object->$name = $value` from global scope.
#[track_caller]
pub fn set(object: &Object, name: &str, value: impl Into<Value>) {
    engine::write_property(object, name, value.into())
        .unwrap_or_else(|e| panic!("{}->{name} = ...: {e:?}", object.class()));
}

/// `$object->$name(...$arguments)` from global scope.
#[track_caller]
pub fn call(object: &Object, name: &str, arguments: &[Value]) -> Value {
    engine::call(object, name, arguments)
        .unwrap_or_else(|e| panic!("{}::{name}(): {e:?}", object.class()))
}

/// `(object) ['name' => $value, ...]`.
pub fn std_object(properties: &[(&str, Value)]) -> Object {
    let mut array = PhpArray::new();
    for (name, value) in properties {
        array.insert(*name, value.clone());
    }
    php2rs_compatibility_tools::value::value::new_object(
        php2rs_compatibility_tools::value::object::StdClass::from_array(array),
    )
}

/// PHPUnit's `assertEquals()`: arrays by key, objects by class and every
/// property (private ones included), scalars loosely.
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
pub fn assert_equals(expected: &Value, actual: &Value) {
    assert!(
        equals(expected, actual),
        "assertEquals failed\nexpected: {expected:#?}\n  actual: {actual:#?}"
    );
}

#[test]
fn every_recorded_class_is_declared() {
    declare();
    for class in RECORDS.iter() {
        let name = text(class, "name");
        if class["kind"] == "enum" {
            assert!(
                php::enum_cases(&name).is_some_and(|cases| !cases.is_empty()),
                "{name} has cases"
            );
            continue;
        }
        assert!(php::class(&name).is_some(), "{name} is declared");
    }
}

// --- Building the anonymous classes of the tests ---

/// A parameter `$name` of type `ty` (none: untyped).
pub fn parameter_info(name: &str, ty: Option<&str>) -> ParameterInfo {
    ParameterInfo {
        name: name.to_owned(),
        ty: ty.map(|t| ReflectionType::parse(t).expect("a PHP type")),
        kind: ParameterKind::Required,
        default: None,
    }
}

/// A public method `$class::$name(...$parameters)`.
pub fn method_info(class: &str, name: &str, parameters: Vec<ParameterInfo>) -> MethodInfo {
    MethodInfo {
        name: name.to_owned(),
        class: class.to_owned(),
        visibility: Visibility::Public,
        binding: Binding::Instance,
        parameters,
        return_type: None,
        returns_reference: false,
    }
}

/// A property `$class::$name` (`public` unless `visibility` says).
pub fn property_info(
    class: &str,
    name: &str,
    visibility: Visibility,
    ty: Option<&str>,
    default: Option<Value>,
) -> PropertyInfo {
    PropertyInfo {
        name: name.to_owned(),
        class: class.to_owned(),
        visibility,
        set_visibility: None,
        kind: PropertyKind::Instance,
        hooks: Hooks::None,
        ty: ty.map(|t| ReflectionType::parse(t).expect("a PHP type")),
        default,
    }
}
