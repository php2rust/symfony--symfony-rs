//! The exceptions of the Serializer that PHP code makes with `new`, and
//! those that an application's denormalizer throws or adds to the errors
//! that the Serializer collects, as
//! `oracle/recorders/serializer_exception_objects.php` recorded them.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_serializer::dependency_injection::service_objects::SERIALIZER;
use php2rs_rustfony_serializer::exception::ErrorObject;
use rstest::{fixture, rstest};
use serde_json::{Map, Value as Json, json};

use super::service_objects::{construct, registry};

type Outcome = Result<Value, Thrown>;

#[fixture]
fn recorded() -> Json {
    serde_json::from_str(include_str!("../data/exception_objects.json")).unwrap()
}

/// `DomainException`, an exception that is not of the component.
#[derive(Debug)]
struct Domain(Value, Value);

impl PhpObject for Domain {
    fn class(&self) -> &'static str {
        "DomainException"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            "DomainException",
            "LogicException",
            "Exception",
            "Throwable",
        ]
        .contains(&class)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<Outcome> {
        Some(Ok(match name {
            "getMessage" => self.0.clone(),
            "getCode" => self.1.clone(),
            "getPrevious" => Value::Null,
            _ => return None,
        }))
    }
}

/// An argument of the recorder.
fn build(part: &Json) -> Value {
    match part {
        Json::Object(part) => {
            if let Some(values) = part.get("array") {
                return PhpArray::list(values.as_array().unwrap().iter().map(build)).into();
            }
            if part.contains_key("object") {
                return Value::new_object(ArrayObject::new(PhpArray::new()));
            }
            let arguments = part["new"][1].as_array().unwrap().iter();
            let arguments: Vec<Value> = arguments.map(build).collect();
            match part["new"][0].as_str().unwrap() {
                "unexpected" => ErrorObject::create_for_unexpected_data_type(&arguments),
                "DomainException" => {
                    Value::new_object(Domain(arguments[0].clone(), arguments[1].clone()))
                }
                class => ErrorObject::construct(class, &arguments).unwrap(),
            }
        }
        Json::Null => Value::Null,
        Json::Bool(given) => (*given).into(),
        Json::Number(given) => given.as_i64().unwrap().into(),
        Json::String(given) => given.as_str().into(),
        Json::Array(_) => unreachable!("an array is {{\"array\": ...}}"),
    }
}

/// The value as the recorder writes it; `row` is what PHP gave, and names
/// the methods to call.
fn shown(value: &Value, row: &Json) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(given) => json!(given),
        Value::Int(given) => json!(given),
        Value::String(given) => json!(given.to_string_lossy()),
        Value::Array(given) => {
            let none = Json::Null;
            let values = given.values().enumerate();
            values
                .map(|(i, value)| shown(value, row.get(i).unwrap_or(&none)))
                .collect()
        }
        Value::Object(object) => {
            let parents = [
                "Symfony\\Component\\Serializer\\Exception\\ExceptionInterface",
                "Symfony\\Component\\Serializer\\Exception\\RuntimeException",
                "Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException",
                "Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException",
                "Symfony\\Component\\Serializer\\Exception\\NotEncodableValueException",
                "Exception",
                "Throwable",
                "RuntimeException",
                "LogicException",
                "InvalidArgumentException",
                "UnexpectedValueException",
            ];
            let parents = parents.iter().filter(|class| object.instance_of(class));
            let call = |method: &str, row: &Json| {
                let given = object.call_method(method, &[]);
                given.map_or_else(
                    || json!(format!("no method {method}")),
                    |given| shown(&given.unwrap(), row),
                )
            };
            let row = row.as_object().cloned().unwrap_or_default();
            let fields = row.iter().map(|(name, row)| {
                let given = match name.as_str() {
                    "class" => json!(object.class()),
                    "message" => call("getMessage", row),
                    "code" => call("getCode", row),
                    "previous" => call("getPrevious", row),
                    "property" => shown(
                        object.properties().get(&Key::from("property")).unwrap(),
                        row,
                    ),
                    "instance_of" => parents.clone().map(|&class| json!(class)).collect(),
                    method => call(method, row),
                };
                (name.clone(), given)
            });
            Json::Object(fields.collect::<Map<_, _>>())
        }
        Value::Float(_) | Value::Resource(_) => unreachable!("neither is recorded"),
    }
}

#[rstest]
fn php_code_makes_the_exceptions_as_in_php(recorded: Json) {
    let made = recorded["made"].as_array().unwrap().iter();
    let made: Vec<(Json, &Json)> = made
        .map(|row| (shown(&build(&row[0]), &row[1]), &row[1]))
        .filter(|(given, row)| given != *row)
        .collect();
    assert_eq!(made, Vec::new());
}

/// Throws the exceptions, or adds them to the collected errors.
#[derive(Debug)]
struct AppDenormalizer(Json);

impl AppDenormalizer {
    fn denormalize(&self, context: &PhpArray) -> Outcome {
        for row in self.0.as_array().unwrap() {
            let error = build(&row[1]);
            let Some(list) = context.get(&Key::from(row[0].as_str().unwrap())) else {
                return Err(Thrown::from_object(error.as_object().unwrap().clone()));
            };
            let list = list.as_object().unwrap();
            list.offset_set(None, error).unwrap()?;
        }
        let count = |key: &str| {
            let list = context.get(&Key::from(key)).and_then(Value::as_object);
            list.map_or(0, |list| list.php_count().unwrap().unwrap())
        };
        let count = [
            count("not_normalizable_value_exceptions"),
            count("extra_attributes_exceptions"),
        ];
        Ok(format!("{}/{}", count[0], count[1]).into())
    }
}

impl PhpObject for AppDenormalizer {
    fn class(&self) -> &'static str {
        "AppDenormalizer"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "Symfony\\Component\\Serializer\\Normalizer\\DenormalizerInterface"
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Outcome> {
        Some(match name {
            "getSupportedTypes" => Ok(php_array!["stdClass" => true].into()),
            "supportsDenormalization" => Ok(true.into()),
            "denormalize" => self.denormalize(arguments[3].as_array().unwrap()),
            _ => return None,
        })
    }
}

#[rstest]
fn an_application_gives_its_own_errors_as_in_php(
    recorded: Json,
    #[values(0, 1, 2, 3, 4, 5, 6, 7, 8)] case: usize,
) {
    let row = &recorded["collected"][case];
    let mut context = PhpArray::new();
    for key in row[1].as_object().into_iter().flat_map(Map::keys) {
        context.insert(Key::from(key.as_str()), Value::from(true));
    }
    let denormalizer = Value::new_object(AppDenormalizer(row[0].clone()));
    let arguments = php_array![php_array![denormalizer]];
    let serializer = construct(&registry(), SERIALIZER, &arguments).unwrap();
    let arguments = [
        PhpArray::new().into(),
        "stdClass".into(),
        Value::Null,
        context.into(),
    ];
    let serializer = serializer.as_object().unwrap();
    let given = serializer.call_method("denormalize", &arguments).unwrap();
    let given = match given {
        Ok(value) => json!({"gives": shown(&value, &row[2]["gives"])}),
        Err(thrown) => {
            let object = Value::Object(thrown.object.unwrap());
            json!({"throws": shown(&object, &row[2]["throws"])})
        }
    };
    assert_eq!(given, row[2]);
}
