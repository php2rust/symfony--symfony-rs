//! Shared test helpers: the fixture classes of `Tests/Fixtures`, declared
//! in the class table as PHP reflects them (recorded by
//! `oracle/recorders/property_info_fixtures.php` into
//! `tests/data/fixtures.json`).
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, Hooks, MethodInfo, ParameterInfo, ParameterKind, PropertyInfo,
    PropertyKind, Type as ReflectionType, Visibility,
};
use php2rs_compatibility_tools::value::{PhpArray, Value, vectors};
use php2rs_rustfony_property_info::{
    ConstructorArgumentTypeExtractor, Context, PropertyAccessExtractor,
    PropertyDescriptionExtractor, PropertyInfoExtractor, PropertyInitializableExtractor,
    PropertyListExtractor, PropertyNameExtractor, PropertyTypeExtractor,
};
use serde_json::Value as Json;
use symfony_type_info::class_table::{self, AttributeSource, ClassKind, ClassSource};
use symfony_type_info::type_context_factory::collect_uses;
use symfony_type_info::{Exception, Type, TypeIdentifier};

/// The namespace of the fixtures.
pub const FIXTURES: &str = "Symfony\\Component\\PropertyInfo\\Tests\\Fixtures\\";

/// The fully qualified name of fixture class `name`
/// (`Dummy::class`).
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

fn visibility(json: &Json, key: &str) -> Option<Visibility> {
    match json[key].as_str()? {
        "private" => Some(Visibility::Private),
        "protected" => Some(Visibility::Protected),
        _ => Some(Visibility::Public),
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

#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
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
        default: json["default"]
            .as_array()
            .map(|_| vectors::decode(&json["default"]).expect("a recorded value")),
    }
}

/// The attributes of the class's own properties.
#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
fn property_attributes(class: &Json) -> Vec<(String, AttributeSource)> {
    list(class, "properties")
        .iter()
        .flat_map(|p| list(p, "attributes").iter().map(move |a| (p, a)))
        .map(|(p, a)| {
            let arguments = match vectors::decode(&a[1]).expect("recorded arguments") {
                Value::Array(arguments) => arguments,
                _ => PhpArray::new(),
            };
            let name = a[0].as_str().expect("an attribute name").to_owned();
            (text(p, "name"), AttributeSource { name, arguments })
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

#[expect(
    clippy::expect_used,
    reason = "recorded fixture data; a failure fails the test"
)]
fn declare() {
    let classes: Vec<Json> =
        serde_json::from_str(include_str!("../data/fixtures.json")).expect("valid JSON");
    let by_name = |name: &str| classes.iter().find(|c| c["name"] == name);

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
        let file_name = format!(
            "{}/tests/Fixtures/{}",
            env!("CARGO_MANIFEST_DIR"),
            text(class, "file")
        );
        let contents = std::fs::read_to_string(&file_name).expect("the fixture file");
        let source = ClassSource {
            uses: collect_uses(&contents),
            file_name: Some(file_name),
            traits: list(class, "traits")
                .iter()
                .filter_map(|t| t.as_str().map(str::to_owned))
                .collect(),
            method_traits: list(class, "method_traits")
                .iter()
                .filter_map(|m| Some((m[0].as_str()?.to_owned(), m[1].as_str()?.to_owned())))
                .collect(),
            trait_use_doc_comments: list(class, "trait_use_docs")
                .iter()
                .filter_map(|doc| doc.as_str().map(str::to_owned))
                .collect(),
            abstract_methods: list(class, "methods")
                .iter()
                .filter(|m| flag(m, "abstract"))
                .map(|m| text(m, "name"))
                .collect(),
            doc_comment: class["doc"].as_str().map(str::to_owned),
            method_doc_comments: doc_comments(class, "methods"),
            property_doc_comments: doc_comments(class, "properties"),
            property_attributes: property_attributes(class),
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
                .map(|c| {
                    (
                        c[0].as_str().expect("a constant name").to_owned(),
                        vectors::decode(&c[1]).expect("a recorded value"),
                    )
                })
                .collect(),
            ..ClassSource::default()
        };
        class_table::declare_with_source(info, kind, source);
    }
}

/// `Tests/Fixtures/DummyExtractor.php`: answers every question.
#[derive(Debug, Default)]
pub struct DummyExtractor;

impl PropertyDescriptionExtractor for DummyExtractor {
    fn get_short_description(&self, _: &str, _: &str, _: &Context) -> Option<String> {
        Some("short".to_owned())
    }

    fn get_long_description(&self, _: &str, _: &str, _: &Context) -> Option<String> {
        Some("long".to_owned())
    }
}

impl PropertyTypeExtractor for DummyExtractor {
    fn get_type(&self, _: &str, _: &str, _: &Context) -> Result<Option<Type>, Exception> {
        Ok(Some(Type::int()))
    }
}

impl ConstructorArgumentTypeExtractor for DummyExtractor {
    fn get_type_from_constructor(&self, _: &str, _: &str) -> Result<Option<Type>, Exception> {
        Ok(Some(Type::string()))
    }
}

impl PropertyAccessExtractor for DummyExtractor {
    fn is_readable(&self, _: &str, _: &str, _: &Context) -> Result<Option<bool>, Exception> {
        Ok(Some(true))
    }

    fn is_writable(&self, _: &str, _: &str, _: &Context) -> Result<Option<bool>, Exception> {
        Ok(Some(true))
    }
}

impl PropertyListExtractor for DummyExtractor {
    fn get_properties(&self, _: &str, _: &Context) -> Result<Option<Vec<String>>, Exception> {
        Ok(Some(vec!["a".to_owned(), "b".to_owned()]))
    }
}

impl PropertyNameExtractor for DummyExtractor {
    fn get_property_name(
        &self,
        _: &str,
        _: &str,
        _: &Context,
    ) -> Result<Option<String>, Exception> {
        Ok(Some("property".to_owned()))
    }
}

impl PropertyInitializableExtractor for DummyExtractor {
    fn is_initializable(&self, _: &str, _: &str, _: &Context) -> Option<bool> {
        Some(true)
    }
}

/// `Tests/Fixtures/NullExtractor.php`: answers nothing.
#[derive(Debug, Default)]
pub struct NullExtractor;

impl PropertyDescriptionExtractor for NullExtractor {
    fn get_short_description(&self, _: &str, _: &str, _: &Context) -> Option<String> {
        None
    }

    fn get_long_description(&self, _: &str, _: &str, _: &Context) -> Option<String> {
        None
    }
}

impl PropertyTypeExtractor for NullExtractor {
    fn get_type(&self, _: &str, _: &str, _: &Context) -> Result<Option<Type>, Exception> {
        Ok(None)
    }
}

impl PropertyAccessExtractor for NullExtractor {
    fn is_readable(&self, _: &str, _: &str, _: &Context) -> Result<Option<bool>, Exception> {
        Ok(None)
    }

    fn is_writable(&self, _: &str, _: &str, _: &Context) -> Result<Option<bool>, Exception> {
        Ok(None)
    }
}

impl PropertyListExtractor for NullExtractor {
    fn get_properties(&self, _: &str, _: &Context) -> Result<Option<Vec<String>>, Exception> {
        Ok(None)
    }
}

impl PropertyNameExtractor for NullExtractor {
    fn get_property_name(
        &self,
        _: &str,
        _: &str,
        _: &Context,
    ) -> Result<Option<String>, Exception> {
        Ok(None)
    }
}

impl PropertyInitializableExtractor for NullExtractor {
    fn is_initializable(&self, _: &str, _: &str, _: &Context) -> Option<bool> {
        None
    }
}

/// `new PropertyInfoExtractor($extractors, ...)` with
/// `[new NullExtractor(), new DummyExtractor()]` for every kind.
pub fn property_info_extractor() -> PropertyInfoExtractor {
    let null = Arc::new(NullExtractor);
    let dummy = Arc::new(DummyExtractor);
    PropertyInfoExtractor::new(
        vec![null.clone(), dummy.clone()],
        vec![null.clone(), dummy.clone()],
        vec![null.clone(), dummy.clone()],
        vec![null.clone(), dummy.clone()],
        vec![null.clone(), dummy.clone()],
    )
    .with_property_name_extractors(vec![null, dummy])
}
