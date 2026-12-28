//! Port of Symfony\Bridge\Twig\Tests\Extension\SerializerExtensionTest.php.
//!
//! Adapted where PHP has something Rust has not: Twig-rs compiles
//! templates to Rust at build time, so `{{ object|serialize(...) }}` is
//! the runtime's `serialize()` that the filter calls, then Twig's HTML
//! escaping (`htmlspecialchars()`). `SerializerModelFixture` is a class
//! declared in the class table with its `#[Groups]` attribute.
//!
//! Upstream: symfony/twig-bridge Tests/Extension/SerializerExtensionTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its extensions as Rc"
)]

use std::rc::Rc;
use std::sync::{Arc, Mutex, Once};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php2rs_compatibility_tools::value::value::{Object, PhpObject};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::encoder::yaml_encoder::YamlEncoder;
use symfony_serializer::exception::Error;
use symfony_serializer::mapping::factory::ClassMetadataFactory;
use symfony_serializer::mapping::loader::AttributeLoader;
use symfony_serializer::normalizer::{
    NormalizerInterface, ObjectNormalizer, ObjectNormalizerArgs, SupportedTypesInterface,
};
use symfony_serializer::php::attribute::{self, Attribute, ClassAttributes};
use symfony_serializer::serializer::Serializer;
use symfony_serializer::{Component, SerializerComponent, SerializerInterface};
use symfony_twig_bridge::extension::{SerializerExtension, SerializerRuntime};
use symfony_type_info::class_table;
use twig::Attr;
use twig::extension::Extension;
use twig::runtime_loader::{FactoryRuntimeLoader, Runtime};

use crate::callables::environment;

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
    let object: Object =
        php2rs_compatibility_tools::value::value::new_object(SerializerModelFixture {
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
    assert_eq!(2, filters.len());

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

#[test]
fn testNormalizeFilter() {
    // normalizerDataProvider()
    for (template, expected_result) in [
        ("normalize_name", "howdy fixture"),
        ("normalize_groups", "name"),
    ] {
        let twig = environment(Rc::new(SerializerExtension));
        twig.add_runtime_loader(Rc::new(FactoryRuntimeLoader::new(vec![(
            SerializerRuntime::CLASS.to_owned(),
            Box::new(|| Ok(Rc::new(runtime()) as Runtime)),
        )])));

        let output = twig
            .render(template.as_bytes(), php_array!["object" => new_fixture()])
            .unwrap();
        assert_eq!(expected_result, String::from_utf8_lossy(&output));
    }
}

/// `new class implements NormalizerInterface`: keeps the format.
#[derive(Debug, Default)]
struct FormatNormalizer {
    #[expect(
        clippy::option_option,
        reason = "the format of the last call, and whether there was a call"
    )]
    format: Mutex<Option<Option<String>>>,
}

impl SerializerComponent for FormatNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface@anonymous".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

impl SupportedTypesInterface for FormatNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> Vec<(String, Option<bool>)> {
        vec![("*".to_owned(), Some(true))]
    }
}

impl NormalizerInterface for FormatNormalizer {
    fn normalize(
        &self,
        _data: &Value,
        format: Option<&str>,
        _context: &PhpArray,
    ) -> Result<Value, Error> {
        *self.format.lock().unwrap() = Some(format.map(str::to_owned));

        Ok(Value::Array(PhpArray::new()))
    }

    fn supports_normalization(
        &self,
        _data: &Value,
        _format: Option<&str>,
        _context: &PhpArray,
    ) -> Result<bool, Error> {
        Ok(true)
    }
}

#[test]
fn testNormalizeWithoutFormatByDefault() {
    let normalizer = Arc::new(FormatNormalizer::default());

    SerializerRuntime::new(normalizer.clone())
        .unwrap()
        .normalize(&new_fixture(), None, &PhpArray::new())
        .unwrap();

    assert_eq!(Some(None), *normalizer.format.lock().unwrap());
    // the filter's default format
    let filters = SerializerExtension.filters();
    let normalize = filters.iter().find(|f| f.name() == b"normalize").unwrap();
    assert!(matches!(
        normalize.rust_callable().unwrap().parameters[1].default,
        Some(Attr::Null)
    ));
}

/// `new class implements SerializerInterface`.
#[derive(Debug)]
struct OnlySerializer;

impl SerializerComponent for OnlySerializer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\SerializerInterface@anonymous".to_owned()
    }

    fn as_serializer(&self) -> Option<&dyn SerializerInterface> {
        Some(self)
    }
}

impl SerializerInterface for OnlySerializer {
    fn serialize(
        &self,
        _data: &Value,
        _format: &str,
        _context: &PhpArray,
    ) -> Result<PhpString, Error> {
        Ok(PhpString::from(""))
    }

    fn deserialize(
        &self,
        _data: &Value,
        _ty: &str,
        _format: &str,
        _context: &PhpArray,
    ) -> Result<Value, Error> {
        Ok(Value::Null)
    }
}

fn assert_requires(error: &twig::Error, filter: &str, interface: &str) {
    assert_eq!("LogicException", error.class());
    assert!(
        String::from_utf8_lossy(error.message()).starts_with(&format!(
            "The \"{filter}\" filter requires a serializer implementing \"{interface}\""
        ))
    );
}

#[test]
fn testNormalizeRequiresANormalizer() {
    let runtime = SerializerRuntime::new(Arc::new(OnlySerializer)).unwrap();

    let error = runtime
        .normalize(&new_fixture(), None, &PhpArray::new())
        .unwrap_err();

    assert_requires(
        &error,
        "normalize",
        "Symfony\\Component\\Serializer\\Normalizer\\NormalizerInterface",
    );
}

#[test]
fn testSerializeRequiresASerializer() {
    let runtime = SerializerRuntime::new(Arc::new(FormatNormalizer::default())).unwrap();

    let error = runtime
        .serialize(&new_fixture(), "json", &PhpArray::new())
        .unwrap_err();

    assert_requires(
        &error,
        "serialize",
        "Symfony\\Component\\Serializer\\SerializerInterface",
    );
}
