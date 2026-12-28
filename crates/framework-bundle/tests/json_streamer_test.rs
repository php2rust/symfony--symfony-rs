//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\JsonStreamerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `JsonStreamer` test case (`functional_app`). The classes of
//! `app/JsonStreamer` are declared as PHP declares them: `Dto\Dummy` and
//! `Height` in the type-info class table and the class runtime, the three
//! transformers as Rust transformers the container makes
//! ([`register_services`]). PHP's results are recorded too
//! (`data/functional/JsonStreamer.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/JsonStreamerTest.php
#![allow(non_snake_case)]

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, engine,
};
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::test::WebTestCase;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_json_streamer::Result;
use symfony_json_streamer::dependency_injection::services::JsonStreamerObject;
use symfony_json_streamer::dependency_injection::{
    PROPERTY_VALUE_TRANSFORMER_INTERFACE, VALUE_OBJECT_TRANSFORMER_INTERFACE,
};
use symfony_json_streamer::transformer::{
    PropertyValueTransformerInterface, ValueObjectTransformerInterface,
};
use symfony_json_streamer::transformers::Transformer;
use symfony_php_classes::{self as php, Attribute, Attributes, Body, UserClass};
use symfony_type_info::Type;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};

use super::functional_app::{AbstractWebTestCase, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\JsonStreamerTest";

/// The namespace of `Tests/Functional/app/JsonStreamer`.
const APP: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\app\\JsonStreamer\\";

fn app(name: &str) -> String {
    format!("{APP}{name}")
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// Declares `Dto\Dummy` and `Height` once, as PHP reflects them.
fn declare_fixtures() {
    static DECLARED: LazyLock<()> = LazyLock::new(|| {
        let dummy = app("Dto\\Dummy");
        let height = app("Height");
        // final class Height { public function __construct(public int
        // $value, public string $unit) {} }
        let info = ClassInfo::new(&height)
            .property(PropertyInfo::new("value").typed("int"))
            .property(PropertyInfo::new("unit").typed("string"))
            .method(
                MethodInfo::new("__construct")
                    .parameter(ParameterInfo::new("value").typed("int"))
                    .parameter(ParameterInfo::new("unit").typed("string")),
            );
        class_table::declare_with_source(
            info.clone(),
            ClassKind::Class,
            ClassSource {
                promoted_properties: vec!["value".to_owned(), "unit".to_owned()],
                ..ClassSource::default()
            },
        );
        php::declare(
            UserClass::new(info)
                .promoted(&["value", "unit"])
                .body("__construct", Body::Statements(Vec::new())),
        );
        // #[JsonStreamable] class Dummy
        let info = ClassInfo::new(&dummy)
            .property(
                PropertyInfo::new("name")
                    .typed("string")
                    .default_value(Value::from("dummy")),
            )
            .property(
                PropertyInfo::new("range")
                    .typed("array")
                    .default_value(Value::Array(PhpArray::list([
                        Value::Int(10),
                        Value::Int(20),
                    ]))),
            )
            .property(
                PropertyInfo::new("height")
                    .typed(&format!("{height}|false"))
                    .default_value(Value::Bool(false)),
            );
        class_table::declare_with_source(info.clone(), ClassKind::Class, ClassSource::default());
        php::declare(UserClass::new(info).attributes(Attributes {
            class: vec![Attribute::new(JSON_STREAMABLE, PhpArray::new())],
            properties: vec![
                (
                    "name".to_owned(),
                    vec![
                        Attribute::new(
                            symfony_json_streamer::attribute::streamed_name::CLASS,
                            php_array![Value::from("@name")],
                        ),
                        Attribute::new(
                            symfony_json_streamer::attribute::value_transformer::CLASS,
                            php_array![
                                "nativeToStream" => "strtoupper",
                                "streamToNative" => "strtolower"
                            ],
                        ),
                    ],
                ),
                (
                    "range".to_owned(),
                    vec![Attribute::new(
                        symfony_json_streamer::attribute::value_transformer::CLASS,
                        php_array![
                            "nativeToStream" => app("RangeToStringValueTransformer"),
                            "streamToNative" => app("StringToRangeValueTransformer")
                        ],
                    )],
                ),
            ],
            methods: Vec::new(),
        }));
    });
    LazyLock::force(&DECLARED);
}

const JSON_STREAMABLE: &str = "Symfony\\Component\\JsonStreamer\\Attribute\\JsonStreamable";

/// `new Height($value, $unit)`.
fn new_height(value: Value, unit: Value) -> Result<Value> {
    declare_fixtures();
    php::new_instance(&app("Height"), &[value, unit])
        .map(Value::Object)
        .map_err(symfony_json_streamer::exception::Error::from_thrown)
}

/// `StringToRangeValueTransformer`: `array_map(static fn (string $v):
/// int => (int) $v, explode('..', $value))`.
struct StringToRangeValueTransformer;

impl PropertyValueTransformerInterface for StringToRangeValueTransformer {
    fn transform(&self, value: &Value, _options: &PhpArray) -> Result<Value> {
        Ok(Value::Array(PhpArray::list(text(value).split("..").map(
            |v| {
                Value::Int(php2rs_compatibility_tools::value::ops::to_int(
                    &Value::from(v),
                ))
            },
        ))))
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }
}

/// `RangeToStringValueTransformer`: `$value[0].'..'.$value[1]`.
struct RangeToStringValueTransformer;

impl PropertyValueTransformerInterface for RangeToStringValueTransformer {
    fn transform(&self, value: &Value, _options: &PhpArray) -> Result<Value> {
        let at = |i: i64| {
            value
                .as_array()
                .and_then(|a| a.get(&php2rs_compatibility_tools::value::Key::Int(i)))
                .map_or_else(String::new, text)
        };
        Ok(Value::from(format!("{}..{}", at(0), at(1))))
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }
}

/// `HeightValueObjectTransformer`.
struct HeightValueObjectTransformer;

impl ValueObjectTransformerInterface for HeightValueObjectTransformer {
    /// `$object->value.' '.$object->unit`.
    fn transform(&self, object: &Value, _options: &PhpArray) -> Result<Value> {
        let read = |name: &str| {
            object
                .as_object()
                .and_then(|o| engine::read_property(o, name).ok())
                .map_or_else(String::new, |v| text(&v))
        };
        Ok(Value::from(format!("{} {}", read("value"), read("unit"))))
    }

    /// `new Height(...explode(' ', $scalar))`.
    fn reverse_transform(&self, scalar: &Value, _options: &PhpArray) -> Result<Value> {
        let scalar = text(scalar);
        let mut parts = scalar.split(' ').map(Value::from);
        new_height(
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
        )
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }

    fn value_object_class_name(&self) -> &'static str {
        static HEIGHT: LazyLock<String> = LazyLock::new(|| app("Height"));
        HEIGHT.as_str()
    }

    fn class(&self) -> &'static str {
        static CLASS: LazyLock<String> = LazyLock::new(|| app("HeightValueObjectTransformer"));
        CLASS.as_str()
    }
}

/// The container's constructors of the three transformers, and what
/// `HeightValueObjectTransformer::getValueObjectClassName()` returns.
pub fn register_services(registry: &mut ClassRegistry) {
    for (name, interface, transformer) in [
        (
            "StringToRangeValueTransformer",
            PROPERTY_VALUE_TRANSFORMER_INTERFACE,
            Transformer::Property(Arc::new(StringToRangeValueTransformer)),
        ),
        (
            "RangeToStringValueTransformer",
            PROPERTY_VALUE_TRANSFORMER_INTERFACE,
            Transformer::Property(Arc::new(RangeToStringValueTransformer)),
        ),
        (
            "HeightValueObjectTransformer",
            VALUE_OBJECT_TRANSFORMER_INTERFACE,
            Transformer::ValueObject(Arc::new(HeightValueObjectTransformer)),
        ),
    ] {
        let class = app(name);
        let constructed = class.clone();
        let metadata = registry
            .class(&class)
            .map_or_else(
                || ClassMetadata::class(&class).with_interfaces(&[interface]),
                |c| (*c).clone(),
            )
            .with_method(
                MethodMetadata::public("getValueObjectClassName")
                    .with_static(true)
                    .with_returns(Value::from(app("Height"))),
            )
            .with_constructor(move |_| {
                declare_fixtures();
                Ok(JsonStreamerObject::transformer(
                    constructed.clone(),
                    transformer.clone(),
                ))
            });
        registry.add_implementation(metadata);
    }
}

fn recorded(kernel: &str) -> &'static serde_json::Value {
    &data("JsonStreamer").expect("recorded")["kernels"][kernel]["json_streamer_runs"]
}

/// `static::getContainer()->get($id)`.
fn service(case: &WebTestCase<AbstractWebTestCase>, id: &str) -> Value {
    case.with_test_container(|container| container.get(id, InvalidBehavior::Exception))
        .expect("getContainer")
        .expect(id)
}

fn boot(case: &WebTestCase<AbstractWebTestCase>, options: &PhpArray) {
    declare_fixtures();
    case.boot_kernel(options).expect("bootKernel");
}

#[test]
fn testWrite() {
    with_test_case(CLASS, "testWrite", |case| {
        boot(case, &php_array!["test_case" => "JsonStreamer"]);
        let writer =
            JsonStreamerObject::writer_of(&service(case, "json_streamer.stream_writer.alias"))
                .expect("a JsonStreamWriter");

        let dummy = php::new_instance(&app("Dto\\Dummy"), &[]).expect("new Dummy()");
        engine::write_property(
            &dummy,
            "height",
            new_height(Value::Int(10), Value::from("meters")).expect("new Height()"),
        )
        .expect("$dummy->height");
        let written = writer
            .write(
                Value::Object(dummy),
                &Type::object_of(&app("Dto\\Dummy")),
                &PhpArray::new(),
            )
            .expect("write")
            .to_string();

        assert_eq!(
            r#"{"@name":"DUMMY","range":"10..20","height":"10 meters"}"#,
            written
        );
        assert_eq!(
            recorded("config.yml")["write"].as_str(),
            Some(written.as_str())
        );
    });
}

#[test]
fn testRead() {
    with_test_case(CLASS, "testRead", |case| {
        boot(case, &php_array!["test_case" => "JsonStreamer"]);
        let reader =
            JsonStreamerObject::reader_of(&service(case, "json_streamer.stream_reader.alias"))
                .expect("a JsonStreamReader");

        let read = reader
            .read(
                br#"{"@name": "DUMMY", "range": "0..1", "height": "10 meters"}"#
                    .as_slice()
                    .into(),
                &Type::object_of(&app("Dto\\Dummy")),
                &PhpArray::new(),
            )
            .expect("read");

        let read = read.as_object().expect("an object").clone();
        let property = |name: &str| engine::read_property(&read, name).expect(name);
        let height = property("height");
        let height = height.as_object().expect("a Height");
        let actual = serde_json::json!({
            "class": read.class(),
            "name": text(&property("name")),
            "range": property("range")
                .as_array()
                .expect("an array")
                .values()
                .map(php2rs_compatibility_tools::value::ops::to_int)
                .collect::<Vec<i64>>(),
            "height": [
                height.class(),
                php2rs_compatibility_tools::value::ops::to_int(&engine::read_property(height, "value").expect("value")),
                text(&engine::read_property(height, "unit").expect("unit")),
            ],
        });
        // assertEquals($expected, ...): name 'dummy', range [0, 1],
        // height new Height(10, 'meters').
        assert_eq!(
            serde_json::json!({
                "class": app("Dto\\Dummy"),
                "name": "dummy",
                "range": [0, 1],
                "height": [app("Height"), 10, "meters"],
            }),
            actual
        );
        assert_eq!(recorded("config.yml")["read"], actual);
    });
}

#[test]
fn testWarmupStreamableClasses() {
    with_test_case(CLASS, "testWarmupStreamableClasses", |case| {
        boot(
            case,
            &php_array!["test_case" => "JsonStreamer", "debug" => true],
        );
        let cache_dir = case
            .with_test_container(|container| container.get_parameter("kernel.cache_dir"))
            .expect("kernel.cache_dir");
        let cache_dir = text(&cache_dir);
        let stream_writers_dir = format!("{cache_dir}/json_streamer/stream_writer/");

        // clear already created stream writers
        let _ = std::fs::remove_dir_all(&stream_writers_dir);

        let warmer = JsonStreamerObject::cache_warmer_of(&service(
            case,
            "json_streamer.cache_warmer.streamer.alias",
        ))
        .expect("a StreamerCacheWarmer");
        warmer.warm_up(&cache_dir, None).expect("warmUp");

        assert!(std::path::Path::new(&stream_writers_dir).exists());
        let mut files: Vec<String> = std::fs::read_dir(&stream_writers_dir)
            .expect("the stream writers")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        files.sort();
        let count = |suffix: &str| files.iter().filter(|f| f.ends_with(suffix)).count();
        assert_eq!(
            (2, 2, 2),
            (count(".php"), count(".php.meta"), count(".php.meta.json"))
        );
        let recorded: Vec<&str> = recorded("config.yml debug")["warm_up"]["files"]
            .as_array()
            .expect("files")
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert_eq!(recorded, files);
    });
}
