//! Port of Symfony\Bridge\Twig\Tests\Extension\SerializerExtensionTest.php.
//!
//! Adapted where PHP has something Rust has not: Twig-rs compiles
//! templates to Rust at build time, so `{{ object|serialize(...) }}` is
//! the runtime's `serialize()` that the filter calls, then Twig's HTML
//! escaping (`htmlspecialchars()`). `SerializerModelFixture` is a class
//! declared in the class table with its `#[Groups]` attribute.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/SerializerExtensionTest.php

use std::sync::{Arc, Once};

use php_value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php_value::value::{Object, PhpObject};
use php_value::{PhpArray, Value, php_array};
use symfony_serializer::Component;
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::encoder::yaml_encoder::YamlEncoder;
use symfony_serializer::mapping::factory::ClassMetadataFactory;
use symfony_serializer::mapping::loader::AttributeLoader;
use symfony_serializer::normalizer::{ObjectNormalizer, ObjectNormalizerArgs};
use symfony_serializer::php::attribute::{self, Attribute, ClassAttributes};
use symfony_serializer::serializer::Serializer;
use symfony_twig_bridge::extension::{SerializerExtension, SerializerRuntime};
use symfony_type_info::class_table;
use twig::extension::Extension;

const FIXTURE: &str = "Symfony\\Bridge\\Twig\\Tests\\Extension\\Fixtures\\SerializerModelFixture";

#[derive(Debug)]
struct SerializerModelFixture {
    info: ClassInfo,
    store: PropertyStore,
}

impl PhpObject for SerializerModelFixture {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }
}

fn fixture_class() -> ClassInfo {
    ClassInfo::new(FIXTURE)
        .property(PropertyInfo::new("name"))
        .property(PropertyInfo::new("title"))
}

/// `new SerializerModelFixture()`.
fn new_fixture() -> Value {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        class_table::declare_class(fixture_class());
        attribute::declare(
            FIXTURE,
            ClassAttributes {
                properties: vec![(
                    "name".to_owned(),
                    vec![Attribute::new(
                        "Symfony\\Component\\Serializer\\Attribute\\Groups",
                        php_array![php_array!["read"]],
                    )],
                )],
                ..ClassAttributes::default()
            },
        );
    });
    let info = fixture_class();
    let object: Object = php_value::value::new_object(SerializerModelFixture {
        store: PropertyStore::new(&info),
        info,
    });
    let store = object.property_store().unwrap();
    store.set("name", Value::from("howdy"));
    store.set("title", Value::from("fixture"));
    Value::Object(object)
}

/// The runtime of `getTwig()`.
fn runtime() -> SerializerRuntime {
    let meta = Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )));
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(meta),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    let serializer = Serializer::new(
        vec![Arc::new(normalizer) as Component],
        vec![
            Arc::new(JsonEncoder::default()) as Component,
            Arc::new(YamlEncoder::new(&PhpArray::new()).unwrap()) as Component,
        ],
        PhpArray::new(),
    )
    .unwrap();
    SerializerRuntime::new(serializer as Component).unwrap()
}

/// Twig's `html` escaping of the filter's result.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `serializerDataProvider()`: the filter's arguments and the result.
const CASES: [(&str, &str, &str); 3] = [
    // {{ object|serialize }}
    (
        "json",
        "",
        "{&quot;name&quot;:&quot;howdy&quot;,&quot;title&quot;:&quot;fixture&quot;}",
    ),
    // {{ object|serialize('yaml') }}
    ("yaml", "", "{ name: howdy, title: fixture }"),
    // {{ object|serialize('yaml', {groups: 'read'}) }}
    ("yaml", "read", "{ name: howdy }"),
];

#[test]
fn testSerializeFilter() {
    let filters = SerializerExtension.filters();
    assert_eq!(1, filters.len());

    let runtime = runtime();
    for (format, groups, expected_result) in CASES {
        let context = if groups.is_empty() {
            PhpArray::new()
        } else {
            php_array!["groups" => groups]
        };
        let serialized = runtime.serialize(&new_fixture(), format, &context).unwrap();
        assert_eq!(
            expected_result,
            escape(&serialized.to_string_lossy()),
            "{format} {groups}"
        );
    }
}
