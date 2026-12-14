//! The classes symfony/json-streamer's tests declare (`Tests/Fixtures`,
//! `Tests/ServiceContainer.php` and the named classes inside the test
//! files), declared as PHP reflects them: in the type-info class table
//! (types, doc comments, `use` imports) and in the class runtime
//! (objects, attributes, method bodies).
//!
//! `oracle/recorders/serializer_fixtures.php symfony/json-streamer`
//! records the classes into `tests/data/fixtures.json`
//! (`scripts/record.sh json-streamer-fixtures`). A method body made of
//! plain statements is recorded as those statements and runs as they say;
//! the other bodies are Rust functions in [`crate::bodies`].
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use php_value::object::EnumCase;
use php_value::reflection::{
    Binding, ClassInfo, Hooks, MethodInfo, ParameterInfo, ParameterKind, PropertyInfo,
    PropertyKind, PropertyStore, Type as ReflectionType, Visibility, engine,
};
use php_value::{Object, PhpArray, Thrown, Value, vectors};
use serde_json::Value as Json;
use symfony_php_classes::{self as php, Attribute, Attributes, Body, Expr, Stmt, UserClass};
use symfony_type_info::TypeIdentifier;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_type_info::type_context_factory::collect_uses;

/// The namespace of the test classes.
pub const TESTS: &str = "Symfony\\Component\\JsonStreamer\\Tests\\";

/// `Tests\Fixtures\Model\$name::class`.
pub fn model(name: &str) -> String {
    format!("{TESTS}Fixtures\\Model\\{name}")
}

/// `Tests\Fixtures\$name::class`.
pub fn fixture(name: &str) -> String {
    format!("{TESTS}Fixtures\\{name}")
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
    list(json, "attributes")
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

/// The directory of the upstream test files.
pub fn upstream_tests() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/json-streamer/Tests")
}

/// The recorded JSON of every class, parsed once.
static RECORDS: LazyLock<Vec<Json>> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/fixtures.json")).expect("valid JSON"));

fn class_info(class: &Json, by_name: &dyn Fn(&str) -> Option<&'static Json>) -> ClassInfo {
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
        parent = record.and_then(|r| r["parent"].as_str());
    }
    info.interfaces = list(class, "interfaces")
        .iter()
        .filter_map(|i| i.as_str().map(str::to_owned))
        .collect();
    info.methods = list(class, "methods").iter().map(method).collect();
    info.properties = list(class, "properties").iter().map(property).collect();
    info
}

fn user_class(class: &Json, info: ClassInfo, rust: &HashMap<String, Body>) -> UserClass {
    let name = text(class, "name");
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
    let lower = name.to_ascii_lowercase();
    for m in list(class, "methods") {
        if m["class"] != name.as_str() || flag(m, "abstract") {
            continue;
        }
        let method_name = text(m, "name");
        let rust_key = format!("{lower}::{}", method_name.to_ascii_lowercase());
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
        for (set, present) in [
            (false, flag(p, "get_hook")),
            (true, !p["set_hook"].is_null()),
        ] {
            if !present {
                continue;
            }
            let key = format!(
                "{lower}::${property_name}::{}",
                if set { "set" } else { "get" }
            );
            let body = rust
                .get(&key)
                .unwrap_or_else(|| panic!("a Rust body for the hook {key}"))
                .clone();
            user = user.hook(&property_name, set, body);
        }
    }
    user
}

fn source(class: &Json) -> ClassSource {
    let name = text(class, "name");
    let file_name = upstream_tests().join(text(class, "file"));
    let contents = std::fs::read_to_string(&file_name).unwrap_or_default();
    ClassSource {
        uses: collect_uses(&contents),
        file_name: Some(file_name.to_string_lossy().into_owned()),
        traits: list(class, "traits")
            .iter()
            .filter_map(|t| t.as_str().map(str::to_owned))
            .collect(),
        doc_comment: class["doc"].as_str().map(str::to_owned),
        method_doc_comments: doc_comments(class, "methods"),
        property_doc_comments: doc_comments(class, "properties"),
        promoted_properties: list(class, "properties")
            .iter()
            .filter(|p| flag(p, "promoted"))
            .map(|p| text(p, "name"))
            .collect(),
        is_abstract: flag(class, "abstract"),
        set_hooks: list(class, "properties")
            .iter()
            .filter(|p| p["class"] == name.as_str())
            .filter_map(|p| {
                let parameters = p["set_hook"].as_array()?;
                let property_name = text(p, "name");
                Some((
                    property_name.clone(),
                    MethodInfo {
                        name: format!("${property_name}::set"),
                        class: name.clone(),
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
    }
}

/// Declares every recorded class once.
pub fn declare() {
    static DECLARED: LazyLock<()> = LazyLock::new(|| {
        let records: &'static [Json] = RECORDS.as_slice();
        let by_name = |name: &str| records.iter().find(|c| c["name"] == name);
        // Enum cases first: property defaults hold them.
        for class in records.iter().filter(|c| c["kind"] == "enum") {
            let cases: Vec<(String, Option<Value>)> = list(class, "cases")
                .iter()
                .map(|c| {
                    (
                        c[0].as_str().expect("a case name").to_owned(),
                        (!c[1].is_null()).then(|| decode(&c[1])),
                    )
                })
                .collect();
            php::declare_enum(&text(class, "name"), &cases);
        }
        let rust = crate::bodies::bodies();
        for class in records {
            let info = class_info(class, &by_name);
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
            class_table::declare_with_source(info.clone(), kind, source(class));
            php::declare(user_class(class, info, &rust));
        }
        crate::bodies::declare_attributes();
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

// --- PHP operations for tests and bodies ---

#[expect(
    dead_code,
    reason = "used by the JsonStreamWriter and JsonStreamReader tests of the next stage"
)]
/// `new $class(...$arguments)`, or what the constructor throws.
pub fn try_new(class: &str, arguments: &[Value]) -> Result<Object, Thrown> {
    declare();
    php::new_instance(class, arguments)
}

#[expect(
    dead_code,
    reason = "used by the JsonStreamWriter and JsonStreamReader tests of the next stage"
)]
/// `new $class(...$arguments)`.
#[track_caller]
pub fn new(class: &str, arguments: &[Value]) -> Object {
    try_new(class, arguments).unwrap_or_else(|e| panic!("new {class}: {e:?}"))
}

#[expect(
    dead_code,
    reason = "used by the JsonStreamWriter and JsonStreamReader tests of the next stage"
)]
/// `new $class(...$arguments)` as a value.
#[track_caller]
pub fn value(class: &str, arguments: &[Value]) -> Value {
    Value::Object(new(class, arguments))
}

#[expect(
    dead_code,
    reason = "used by the JsonStreamWriter and JsonStreamReader tests of the next stage"
)]
/// `$object->$name` from global scope.
#[track_caller]
pub fn get(object: &Object, name: &str) -> Value {
    engine::read_property(object, name)
        .unwrap_or_else(|e| panic!("{}->{name}: {e:?}", object.class()))
}

#[expect(
    dead_code,
    reason = "used by the JsonStreamWriter and JsonStreamReader tests of the next stage"
)]
/// `$object->$name = $value` from global scope.
#[track_caller]
pub fn set(object: &Object, name: &str, value: impl Into<Value>) {
    engine::write_property(object, name, value.into())
        .unwrap_or_else(|e| panic!("{}->{name} = ...: {e:?}", object.class()));
}

#[expect(
    dead_code,
    reason = "used by the JsonStreamWriter and JsonStreamReader tests of the next stage"
)]
/// `DummyBackedEnum::$case` (or another recorded enum's case).
pub fn enum_case(class: &str, case: &str) -> Value {
    declare();
    let cases = php::enum_cases(class).unwrap_or_default();
    Value::Object(
        cases
            .into_iter()
            .find(|c| {
                c.downcast_ref::<EnumCase>()
                    .is_some_and(|e| e.name() == case)
            })
            .unwrap_or_else(|| panic!("{class}::{case}")),
    )
}

#[expect(
    dead_code,
    reason = "used by the JsonStreamWriter and JsonStreamReader tests of the next stage"
)]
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

#[expect(
    dead_code,
    reason = "used by the JsonStreamWriter and JsonStreamReader tests of the next stage"
)]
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
        assert!(class_table::get(&name).is_some(), "{name} is declared");
    }
}
