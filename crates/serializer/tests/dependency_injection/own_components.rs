//! A normalizer, an encoder and a name converter of an application's own classes in the
//! Serializer, as `oracle/recorders/serializer_objects.php` recorded them.
//!
//! Upstream: none

use std::sync::Mutex;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, json, ops, php_array};
use php2rs_rustfony_serializer::dependency_injection::register_classes;
use php2rs_rustfony_serializer::dependency_injection::service_objects::{
    ARRAY_DENORMALIZER, ATTRIBUTE_LOADER, CLASS_METADATA_FACTORY, JSON_DECODE, JSON_ENCODE,
    JSON_ENCODER, METADATA_AWARE_NAME_CONVERTER, SERIALIZER,
};
use rstest::{fixture, rstest};
use serde_json::{Value as Json, json};
use symfony_dependency_injection::class_metadata::ClassRegistry;

const PRICE: &str = "Price";

fn string(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn is_one_of(class: &str, interfaces: &[&str]) -> bool {
    interfaces
        .iter()
        .any(|interface| class == format!("Symfony\\Component\\Serializer\\{interface}"))
}

#[derive(Debug)]
struct Price(Value);

impl PhpObject for Price {
    fn class(&self) -> &'static str {
        PRICE
    }

    fn properties(&self) -> PhpArray {
        php_array!["amount" => self.0.clone()]
    }

    fn instance_of(&self, class: &str) -> bool {
        class == PRICE
    }
}

fn price(amount: impl Into<Value>) -> Value {
    Value::new_object(Price(amount.into()))
}

fn amount(value: &Value) -> Option<&Value> {
    let price = value.as_object()?.downcast_ref::<Price>()?;
    Some(&price.0)
}

#[derive(Debug, Default)]
struct PriceNormalizer {
    normalizer: Mutex<Value>,
}

impl PriceNormalizer {
    fn normalize(&self, arguments: &[Value]) -> Result<Value, Thrown> {
        let amount = amount(&arguments[0]).unwrap();
        if amount.is_null() {
            let message = "A price without an amount";
            return Err(Thrown::new("DomainException", message, 3));
        }
        if amount.as_object().is_some() {
            let normalizer = self.normalizer.lock().unwrap().clone();
            let given = [amount.clone(), arguments[1].clone(), arguments[2].clone()];
            let inner = call(&normalizer, "normalize", &given)?;
            return Ok(format!("inner {}", string(&inner)).into());
        }
        let context = arguments[2].as_array().unwrap();
        let currency = context
            .get(&"currency".into())
            .map_or_else(|| "EUR".to_owned(), string);
        Ok(format!("{} {currency} {}", string(amount), string(&arguments[1])).into())
    }
}

impl PhpObject for PriceNormalizer {
    fn class(&self) -> &'static str {
        "PriceNormalizer"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let interfaces = [
            "Normalizer\\NormalizerInterface",
            "Normalizer\\DenormalizerInterface",
            "Normalizer\\NormalizerAwareInterface",
        ];
        is_one_of(class, &interfaces)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name {
            "getSupportedTypes" => Ok(php_array![PRICE => true].into()),
            "supportsNormalization" => Ok(amount(&arguments[0]).is_some().into()),
            "normalize" => self.normalize(arguments),
            "supportsDenormalization" => Ok((arguments[1] == PRICE.into()).into()),
            "denormalize" => Ok(price(ops::to_int(&arguments[0]))),
            "setNormalizer" => {
                *self.normalizer.lock().unwrap() = arguments[0].clone();
                Ok(Value::Null)
            }
            _ => return None,
        })
    }
}

#[derive(Debug)]
struct LinesEncoder;

impl PhpObject for LinesEncoder {
    fn class(&self) -> &'static str {
        "LinesEncoder"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let interfaces = ["Encoder\\EncoderInterface", "Encoder\\DecoderInterface"];
        is_one_of(class, &interfaces)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name {
            "supportsEncoding" | "supportsDecoding" => (arguments[0] == "lines".into()).into(),
            "encode" => {
                let lines: Vec<String> = arguments[0].as_array()?.values().map(string).collect();
                lines.join("\n").into()
            }
            "decode" => {
                let text = string(&arguments[0]);
                PhpArray::list(text.split('\n').map(Value::from)).into()
            }
            _ => return None,
        }))
    }
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object.call_method(method, arguments).unwrap()
}

#[derive(Debug)]
struct PrefixConverter;

impl PhpObject for PrefixConverter {
    fn class(&self) -> &'static str {
        "PrefixConverter"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &["NameConverter\\NameConverterInterface"])
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let prefix = arguments[3].as_array()?.get(&"prefix".into());
        let parts = [
            name[..1].to_owned(),
            string(&arguments[0]),
            string(&arguments[1]),
            string(&arguments[2]),
            prefix.map_or_else(String::new, string),
        ];
        Some(Ok(parts.join(":").into()))
    }
}

/// `new $class(...$arguments)`.
fn construct(class: &str, arguments: &PhpArray) -> Value {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let constructor = registry.class(class).unwrap().constructor.clone().unwrap();
    constructor.call(arguments).unwrap()
}

/// The recorder's `$converter`.
#[fixture]
fn converter() -> Value {
    let loader = construct(ATTRIBUTE_LOADER, &PhpArray::new());
    let factory = construct(CLASS_METADATA_FACTORY, &php_array![loader]);
    let converter = Value::new_object(PrefixConverter);
    construct(
        METADATA_AWARE_NAME_CONVERTER,
        &php_array![factory, converter],
    )
}

/// The recorder's `$serializer`.
#[fixture]
fn serializer() -> Value {
    let normalizer = Value::new_object(PriceNormalizer::default());
    let denormalizer = construct(ARRAY_DENORMALIZER, &PhpArray::new());
    let encoder = Value::new_object(LinesEncoder);
    construct(
        SERIALIZER,
        &php_array![php_array![normalizer, denormalizer], php_array![encoder]],
    )
}

/// The JSON of what a call gives.
fn shown(value: &Value) -> Json {
    match value {
        Value::Bool(value) => json!(value),
        Value::Int(value) => json!(value),
        Value::Array(list) => list.values().map(shown).collect(),
        value => amount(value).map_or_else(|| json!(string(value)), shown),
    }
}

/// What PHP recorded for the case `name`.
fn recorded(name: &str) -> Json {
    let cases: Json = serde_json::from_str(include_str!("../data/objects.json")).unwrap();
    cases[name].clone()
}

/// What a call gives, or the exception that it throws.
fn outcome(result: Result<Value, Thrown>) -> Json {
    match result {
        Ok(value) => json!({"gives": shown(&value)}),
        Err(thrown) => json!({
            "throws": thrown.class,
            "message": thrown.message.to_string_lossy(),
            "code": thrown.code,
        }),
    }
}

fn prices() -> Value {
    php_array![price(5), price(price(7))].into()
}

#[rstest]
#[case::serialize("serialize", "serialize", vec![prices(), "lines".into()])]
#[case::serialize_with_context(
    "serialize_with_context",
    "serialize",
    vec![prices(), "lines".into(), php_array!["currency" => "JPY"].into()]
)]
#[case::normalize("normalize", "normalize", vec![price(5)])]
#[case::normalize_throws(
    "normalize_throws",
    "normalize",
    vec![php_array![price(Value::Null)].into()]
)]
#[case::deserialize(
    "deserialize",
    "deserialize",
    vec!["3\n4".into(), "Price[]".into(), "lines".into()]
)]
#[case::supports_normalization(
    "supports_normalization",
    "supportsNormalization",
    vec![price(5)]
)]
#[case::supports_denormalization(
    "supports_denormalization",
    "supportsDenormalization",
    vec!["3".into(), PRICE.into()]
)]
#[case::supports_encoding("supports_encoding", "supportsEncoding", vec!["lines".into()])]
#[case::supports_decoding("supports_decoding", "supportsDecoding", vec!["json".into()])]
#[case::unknown_format("unknown_format", "serialize", vec![prices(), "json".into()])]
fn the_components_of_an_application_work_as_in_php(
    serializer: Value,
    #[case] name: &str,
    #[case] method: &str,
    #[case] arguments: Vec<Value>,
) {
    assert_eq!(
        outcome(call(&serializer, method, &arguments)),
        recorded(name)
    );
}

#[rstest]
#[case::normalize(
    "normalize_name",
    "normalize",
    vec!["amount".into(), Value::Null, "json".into(), php_array!["prefix" => "p"].into()]
)]
#[case::denormalize("denormalize_name", "denormalize", vec!["amount".into()])]
fn the_name_converter_of_an_application_works_as_in_php(
    converter: Value,
    #[case] name: &str,
    #[case] method: &str,
    #[case] arguments: Vec<Value>,
) {
    assert_eq!(
        outcome(call(&converter, method, &arguments)),
        recorded(name)
    );
}

/// A `JsonEncoder` with an application's settings.
fn json_encoder() -> Value {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let make = |class: &str, arguments: PhpArray| {
        let constructor = registry.class(class).unwrap().constructor.clone();
        constructor.unwrap().call(&arguments).unwrap()
    };
    let options = json::JSON_HEX_TAG | json::JSON_UNESCAPED_UNICODE;
    let encode = php_array!["json_encode_options" => options];
    let decode = php_array!["json_decode_recursion_depth" => 2];
    let parts = php_array![
        make(JSON_ENCODE, php_array![encode]),
        make(JSON_DECODE, php_array![decode]),
    ];
    make(JSON_ENCODER, parts)
}

#[rstest]
#[case::encode("json_encode", "encode", php_array!["<é>", "/"], PhpArray::new())]
#[case::encode_context(
    "json_encode_context",
    "encode",
    php_array!["<é>", "/"],
    php_array!["json_encode_options" => json::JSON_UNESCAPED_SLASHES]
)]
#[case::decode("json_decode", "decode", "[1, \"a\"]", PhpArray::new())]
#[case::decode_depth("json_decode_depth", "decode", "[[[1]]]", PhpArray::new())]
fn the_json_encoder_takes_its_parts_as_in_php(
    #[case] name: &str,
    #[case] method: &str,
    #[case] data: impl Into<Value>,
    #[case] context: PhpArray,
) {
    let arguments = [data.into(), "json".into(), context.into()];
    assert_eq!(
        outcome(call(&json_encoder(), method, &arguments)),
        recorded(name)
    );
}
