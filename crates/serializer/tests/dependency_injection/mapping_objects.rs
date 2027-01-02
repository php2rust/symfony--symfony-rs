//! The metadata of the mapping called by name, and an `ObjectNormalizer`
//! with an application's own loader, metadata factory and discriminator
//! resolver, as `oracle/recorders/serializer_mapping_objects.php` recorded
//! them.
//!
//! Upstream: none

use std::collections::HashMap;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_serializer::dependency_injection::service_objects::{
    CLASS_METADATA_FACTORY, JSON_ENCODER, LOADER_CHAIN, OBJECT_NORMALIZER, SERIALIZER,
};
use php2rs_rustfony_serializer::mapping::ClassDiscriminatorMapping;
use php2rs_rustfony_serializer::mapping::objects::{
    AttributeMetadataObject, CLASS_DISCRIMINATOR_RESOLVER_INTERFACE,
    CLASS_METADATA_FACTORY_INTERFACE, ClassMetadataObject, LOADER_INTERFACE,
};
use rstest::{fixture, rstest};
use serde_json::{Value as Json, json};
use symfony_property_access::PropertyPath;

use super::service_objects::{construct, registry};

type Outcome = Result<Value, Thrown>;

#[fixture]
fn recorded() -> Json {
    serde_json::from_str(include_str!("../data/mapping_objects.json")).unwrap()
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Outcome {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

/// An argument of the recorder.
fn build(part: &Json, objects: &HashMap<String, Value>) -> Value {
    match part {
        Json::Object(part) => {
            if let Some(name) = part.get("ref") {
                return objects[name.as_str().unwrap()].clone();
            }
            if let Some(path) = part.get("path") {
                return PropertyPath::new(path.as_str().unwrap()).unwrap().object();
            }
            let entries = part["array"].as_array().unwrap().iter();
            let entries = entries.map(|entry| {
                let key = match &entry[0] {
                    Json::Number(key) => Key::Int(key.as_i64().unwrap()),
                    key => Key::from(key.as_str().unwrap()),
                };
                (key, build(&entry[1], objects))
            });
            PhpArray::from_iter(entries).into()
        }
        Json::Null => Value::Null,
        Json::Bool(given) => (*given).into(),
        Json::Number(given) => given.as_i64().unwrap().into(),
        Json::String(given) => given.as_str().into(),
        Json::Array(_) => unreachable!("an array is {{\"array\": ...}}"),
    }
}

/// A result as the recorder writes it.
fn shown(value: &Value) -> Json {
    let text = |value: &Value| {
        let text = value.to_php_string_or_stringable().unwrap();
        text.to_string_lossy().into_owned()
    };
    match value {
        Value::Null => Json::Null,
        Value::Bool(given) => json!(given),
        Value::Int(given) => json!(given),
        Value::Array(given) => {
            let entries = given.iter().map(|(key, value)| match key {
                Key::Int(key) => json!([key, shown(value)]),
                Key::Str(_) => json!([String::from_utf8_lossy(&key.bytes()), shown(value)]),
            });
            json!({"array": entries.collect::<Vec<_>>()})
        }
        Value::Object(object) => {
            if let Some(mapping) = object.downcast_ref::<ClassDiscriminatorMapping>() {
                return json!({"mapping": mapping.get_type_property()});
            }
            if object.downcast_ref::<PropertyPath>().is_some() {
                return json!({"path": text(value)});
            }
            json!({object.class(): text(&call(value, "getName", &[]).unwrap())})
        }
        other => json!(text(other)),
    }
}

#[rstest]
fn the_metadata_answers_by_name_as_in_php(recorded: Json) {
    let mut objects = HashMap::new();
    let mut differences = Vec::new();
    for step in recorded["steps"].as_array().unwrap() {
        let arguments = step[2].as_array().unwrap().iter();
        let arguments: Vec<Value> = arguments.map(|part| build(part, &objects)).collect();
        let (name, method) = (step[0].as_str().unwrap(), step[1].as_str().unwrap());
        if method == "new" {
            let class = step[2][0].as_str().unwrap();
            let construct = match class.rsplit('\\').next().unwrap() {
                "AttributeMetadata" => AttributeMetadataObject::construct,
                "ClassMetadata" => ClassMetadataObject::construct,
                _ => ClassDiscriminatorMapping::construct,
            };
            objects.insert(name.to_owned(), construct(&arguments[1..]));
            continue;
        }
        let given = shown(&call(&objects[name], method, &arguments).unwrap());
        if given != step[3] {
            differences.push((step, given));
        }
    }
    assert_eq!(differences, Vec::new());
}

/// The application's classes of the recorder.
#[derive(Debug)]
enum App {
    /// Gives the class the attributes `shown`, `renamed`, `hidden`, `extra`.
    Loader,
    /// Adds a group to the attribute `extra` of the metadata it gets.
    Factory(Value),
    /// Gives each `stdClass` the type `app`.
    Resolver,
}

impl App {
    fn load(metadata: &Value) -> Outcome {
        for name in ["shown", "renamed", "hidden", "extra"] {
            let attribute = AttributeMetadataObject::construct(&[name.into()]);
            let group = if name == "hidden" { "admin" } else { "app" };
            call(&attribute, "addGroup", &[group.into()])?;
            call(metadata, "addAttributeMetadata", &[attribute])?;
        }
        Ok(true.into())
    }

    fn metadata(inner: &Value, arguments: &[Value]) -> Outcome {
        let metadata = call(inner, "getMetadataFor", arguments)?;
        let attributes = call(&metadata, "getAttributesMetadata", &[])?;
        let extra = attributes
            .as_array()
            .unwrap()
            .get(&Key::from("extra"))
            .unwrap();
        call(extra, "addGroup", &["factory".into()])?;
        Ok(metadata)
    }
}

impl PhpObject for App {
    fn class(&self) -> &'static str {
        match self {
            Self::Loader => "AppLoader",
            Self::Factory(_) => "AppFactory",
            Self::Resolver => "AppResolver",
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            == match self {
                Self::Loader => LOADER_INTERFACE,
                Self::Factory(_) => CLASS_METADATA_FACTORY_INTERFACE,
                Self::Resolver => CLASS_DISCRIMINATOR_RESOLVER_INTERFACE,
            }
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Outcome> {
        Some(match (self, name) {
            (Self::Loader, "loadClassMetadata") => Self::load(&arguments[0]),
            (Self::Factory(inner), "getMetadataFor") => Self::metadata(inner, arguments),
            (Self::Factory(inner), "hasMetadataFor") => call(inner, name, arguments),
            (Self::Resolver, "getMappingForClass" | "getMappingForMappedObject") => {
                Ok(ClassDiscriminatorMapping::construct(&[
                    "kind".into(),
                    php_array!["app" => "stdClass"].into(),
                ]))
            }
            (Self::Resolver, "getTypeForMappedObject") => Ok("app".into()),
            _ => return None,
        })
    }
}

fn serialize(resolver: &str, context: PhpArray) -> String {
    let registry = registry();
    let make = |class: &str, arguments: PhpArray| construct(&registry, class, &arguments).unwrap();
    let loader = Value::new_object(App::Loader);
    let chain = make(LOADER_CHAIN, php_array![php_array![loader]]);
    let factory = make(CLASS_METADATA_FACTORY, php_array![chain]);
    let factory = Value::new_object(App::Factory(factory));
    let resolver = match resolver {
        "none" => Value::Null,
        _ => Value::new_object(App::Resolver),
    };
    let normalizer = make(
        OBJECT_NORMALIZER,
        php_array![factory, Value::Null, Value::Null, Value::Null, resolver],
    );
    let encoder = make(JSON_ENCODER, PhpArray::new());
    let serializer = make(
        SERIALIZER,
        php_array![php_array![normalizer], php_array![encoder]],
    );
    let data =
        php_array!["shown" => 1, "renamed" => 2, "hidden" => 3, "extra" => 4, "unknown" => 5];
    let data = StdClass::object(data);
    let text = call(
        &serializer,
        "serialize",
        &[data, "json".into(), context.into()],
    );
    shown(&text.unwrap()).as_str().unwrap().to_owned()
}

#[rstest]
fn an_application_gives_its_own_mapping_as_in_php(
    recorded: Json,
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] case: usize,
) {
    let row = &recorded["serialized"][case];
    let mut context = PhpArray::new();
    if let Some(groups) = row[1].get("groups").and_then(Json::as_array) {
        let groups = groups
            .iter()
            .map(|group| Value::from(group.as_str().unwrap()));
        context.insert(Key::from("groups"), PhpArray::list(groups).into());
    }
    let text = serialize(row[0].as_str().unwrap(), context);
    assert_eq!(text, row[2].as_str().unwrap());
}
