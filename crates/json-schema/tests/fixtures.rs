//! The classes of `Tests/Fixtures`, declared as PHP reflects them
//! (recorded by `oracle/recorders/json_schema_fixtures.php` into
//! `tests/data/fixtures.json`) in the class table, with their attributes for the
//! serializer and the validator.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Once};

use php2rs_compatibility_tools::value::object::{Closure, GenericObject};
use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, Hooks, MethodInfo, ParameterInfo, ParameterKind, PropertyInfo,
    PropertyKind, Type as ReflectionType, Visibility,
};
use php2rs_compatibility_tools::value::string::trim;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array, vectors};
use php2rs_rustfony_json_schema::attribute::JsonSchemaConstraint;
use serde_json::Value as Json;
use symfony_serializer::php::attribute as serializer_attribute;
use symfony_type_info::TypeIdentifier;
use symfony_type_info::class_table::{self, AttributeSource, ClassKind, ClassSource};
use symfony_validator::constraints::arguments::{self, Signature};
use symfony_validator::constraints::compound::Compound;
use symfony_validator::php::attribute::{self as validator_attribute, Argument};
use symfony_validator::validator::ConstraintObject;

/// `Tests\Fixtures\$name::class`, declared.
pub fn fixture(name: &str) -> String {
    declare_fixtures();
    format!("Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\{name}")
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
        default: json.get("default").map(default_value),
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
        default: json["default"]
            .as_array()
            .map(|_| vectors::decode(&json["default"]).expect("a recorded value")),
    }
}

/// A recorded default. An object (`["object", class]`) is one that the
/// generator must not read.
fn default_value(json: &Json) -> Value {
    match json[0].as_str() {
        Some("object") => Value::new_object(GenericObject::new(
            json[1].as_str().expect("a class name"),
            PhpArray::new(),
        )),
        Some("array") => Value::Array(
            array_of(&json[1])
                .iter()
                .map(|pair| (recorded_key(&pair[0]), default_value(&pair[1])))
                .collect(),
        ),
        _ => vectors::decode(json).expect("a recorded value"),
    }
}

fn array_of(json: &Json) -> &[Json] {
    json.as_array().map_or(&[], Vec::as_slice)
}

fn recorded_key(json: &Json) -> Key {
    Key::from_value(&vectors::decode(json).expect("a recorded key")).expect("a key")
}

fn doc_comments(json: &Json, key: &str) -> Vec<(String, String)> {
    list(json, key)
        .iter()
        .filter(|m| m["doc"].is_string())
        .map(|m| (text(m, "name"), text(m, "doc")))
        .collect()
}

/// The recorded classes.
fn recorded() -> &'static [Json] {
    static CLASSES: LazyLock<Vec<Json>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("data/fixtures.json")).expect("valid JSON")
    });
    &CLASSES
}

/// The `#[JsonSchemaConstraint]` attributes of the parameter of a method.
pub fn parameter_constraints(class: &str, method: &str, name: &str) -> Vec<JsonSchemaConstraint> {
    let class = recorded().iter().find(|c| c["name"] == class);
    let find = |json: &'static Json, key: &str, name: &str| {
        list(json, key).iter().find(|m| m["name"] == name)
    };
    class
        .and_then(|class| find(class, "methods", method))
        .and_then(|method| find(method, "parameters", name))
        .map_or(&[][..], |parameter| list(parameter, "attributes"))
        .iter()
        .map(|attribute| {
            assert_eq!(attribute[0], JsonSchemaConstraint::CLASS);
            let arguments = vectors::decode(&attribute[1]).expect("recorded arguments");
            JsonSchemaConstraint::new(arguments.as_array().expect("an array"))
                .expect("a constraint")
        })
        .collect()
}

fn declare() {
    let classes = recorded();
    let by_name = |name: &str| classes.iter().find(|c| c["name"] == name);

    register_nested_code_constraint();
    for class in classes {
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
        let source = ClassSource {
            uses: class["uses"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(alias, name)| (alias.clone(), name.as_str().expect("a class").to_owned()))
                .collect(),
            file_name: Some(text(class, "file")),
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
            property_attributes: json_schema_constraints(&class["attributes"]),
            promoted_properties: list(class, "properties")
                .iter()
                .filter(|p| flag(p, "promoted"))
                .map(|p| text(p, "name"))
                .collect(),
            is_abstract: flag(class, "abstract"),
            set_hooks: set_hooks(class),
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
        declare_attributes(&name, &class["attributes"]);
        if class["kind"] == "enum" {
            symfony_php_classes::declare_enum(&name, &enum_cases(class));
        }
    }

    for class in ["Uuid", "Ulid"] {
        class_table::declare_class(ClassInfo::new(&format!("Symfony\\Component\\Uid\\{class}")));
    }
}

/// The set hooks of the class's own properties.
fn set_hooks(class: &Json) -> Vec<(String, MethodInfo)> {
    list(class, "properties")
        .iter()
        .filter(|p| p["class"] == class["name"])
        .filter_map(|p| {
            let parameters = p["set_hook"].as_array()?;
            let property_name = text(p, "name");
            Some((
                property_name.clone(),
                MethodInfo {
                    name: format!("${property_name}::set"),
                    class: text(class, "name"),
                    parameters: parameters.iter().map(parameter).collect(),
                    ..MethodInfo::new("set")
                },
            ))
        })
        .collect()
}

fn enum_cases(class: &Json) -> Vec<(String, Option<Value>)> {
    list(class, "cases")
        .iter()
        .map(|case| {
            (
                case[0].as_str().expect("a case name").to_owned(),
                (!case[1].is_null()).then(|| vectors::decode(&case[1]).expect("a recorded value")),
            )
        })
        .collect()
}

// --- Attributes ---

const VALIDATOR: &str = "Symfony\\Component\\Validator\\Constraint";

/// Declares the attributes for the components that read them.
fn declare_attributes(class: &str, attributes: &Json) {
    validator_attribute::declare(
        class,
        validator_attribute::ClassAttributes {
            class: attribute_list(&attributes["class"], validator_attribute_of),
            properties: members(&attributes["properties"], validator_attribute_of),
            methods: members(&attributes["methods"], validator_attribute_of),
        },
    );
    serializer_attribute::declare(
        class,
        serializer_attribute::ClassAttributes {
            class: attribute_list(&attributes["class"], serializer_attribute_of),
            properties: members(&attributes["properties"], serializer_attribute_of),
            methods: members(&attributes["methods"], serializer_attribute_of),
        },
    );
}

/// The attributes that `read` knows.
fn attribute_list<T>(json: &Json, read: fn(&str, &Json) -> Option<T>) -> Vec<T> {
    array_of(json)
        .iter()
        .filter_map(|a| read(&text(a, "name"), &a["arguments"]))
        .collect()
}

fn members<T>(json: &Json, read: fn(&str, &Json) -> Option<T>) -> Vec<(String, Vec<T>)> {
    array_of(json)
        .iter()
        .map(|m| {
            let name = m[0].as_str().expect("a member name").to_owned();
            (name, attribute_list(&m[1], read))
        })
        .collect()
}

fn serializer_attribute_of(
    name: &str,
    arguments: &Json,
) -> Option<serializer_attribute::Attribute> {
    name.starts_with("Symfony\\Component\\Serializer\\")
        .then(|| serializer_attribute::Attribute::new(name, plain_arguments(arguments)))
}

fn validator_attribute_of(name: &str, json: &Json) -> Option<validator_attribute::Attribute> {
    name.starts_with(VALIDATOR)
        .then(|| validator_attribute::Attribute {
            name: name.to_owned(),
            arguments: arguments(json),
        })
}

/// The `#[JsonSchemaConstraint]` attributes of the properties.
fn json_schema_constraints(attributes: &Json) -> Vec<(String, AttributeSource)> {
    members(&attributes["properties"], |name, arguments| {
        (name == JsonSchemaConstraint::CLASS).then(|| AttributeSource {
            name: name.to_owned(),
            arguments: plain_arguments(arguments),
        })
    })
    .into_iter()
    .flat_map(|(property, list)| list.into_iter().map(move |a| (property.clone(), a)))
    .collect()
}

/// Recorded arguments without objects
/// (`oracle/recorders/lib/attributes.php`).
fn plain_arguments(json: &Json) -> PhpArray {
    array_of(json)
        .iter()
        .map(|pair| (recorded_key(&pair[0]), default_value(&pair[1])))
        .collect()
}

/// Recorded arguments: an integer key is positional, a string key named.
fn arguments(json: &Json) -> Vec<(Option<String>, Argument)> {
    array_of(json)
        .iter()
        .map(|pair| {
            let name = match recorded_key(&pair[0]) {
                Key::Str(name) => Some(name.to_string_lossy().into_owned()),
                Key::Int(_) => None,
            };
            let value = if name.as_deref() == Some("normalizer") {
                Argument::Value(normalize())
            } else {
                argument(&pair[1])
            };
            (name, value)
        })
        .collect()
}

fn argument(json: &Json) -> Argument {
    match json[0].as_str() {
        Some("new") => Argument::New(
            json[1].as_str().expect("a class name").to_owned(),
            arguments(&json[2]),
        ),
        Some("array") => Argument::Array(
            array_of(&json[1])
                .iter()
                .map(|pair| (recorded_key(&pair[0]), argument(&pair[1])))
                .collect(),
        ),
        _ => Argument::Value(vectors::decode(json).expect("a recorded value")),
    }
}

/// `NormalizedNotBlank::normalize(...)`, the only recorded normalizer.
fn normalize() -> Value {
    Closure::object(|arguments| {
        let text = arguments[0].to_php_string().unwrap_or_default();
        match trim(text.as_bytes()) {
            b"" => Value::from("Untitled"),
            trimmed => Value::String(PhpString::from(trimmed)),
        }
    })
}

/// `Tests/Fixtures/NestedCodeConstraint.php`: a compound constraint around
/// a sequence of constraints.
fn register_nested_code_constraint() {
    arguments::register(
        Signature {
            class: "Symfony\\Component\\JsonSchema\\Tests\\Fixtures\\NestedCodeConstraint",
            parameters: &["groups", "payload"],
            required: 0,
        },
        |bound| {
            let new = |class: &str, arguments: Vec<(Option<String>, Value)>| {
                arguments::new_constraint(
                    &format!("{VALIDATOR}s\\{class}"),
                    arguments::Arguments(arguments),
                )
            };
            let named = |name: &str, value: Value| (Some(name.to_owned()), value);
            let constraints = [
                new("NotBlank", vec![])?,
                new(
                    "Length",
                    vec![named("min", 3.into()), named("max", 12.into())],
                )?,
                new(
                    "Regex",
                    vec![
                        (None, "/^[a-z]+$/".into()),
                        named("groups", php_array!["strict"].into()),
                    ],
                )?,
            ];
            let sequence = new(
                "Sequentially",
                vec![(
                    None,
                    PhpArray::list(constraints.map(ConstraintObject::value)).into(),
                )],
            )?;
            Ok(Arc::new(Compound::new(
                fixture("NestedCodeConstraint"),
                vec![sequence],
                bound.common()?,
            )?))
        },
    );
}
