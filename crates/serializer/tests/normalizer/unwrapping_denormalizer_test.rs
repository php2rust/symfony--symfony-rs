//! UnwrappingDenormalizerTest.php at symfony/serializer. The mock
//! serializer gives back an object with the properties of `ObjectDummy`
//! that the tests read (`foo`, `bar`, `baz`).
//!
//! Upstream: symfony/serializer Tests/Normalizer/UnwrappingDenormalizerTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::normalizer::unwrapping_denormalizer::UNWRAP_PATH;
use php2rs_rustfony_serializer::normalizer::{
    DenormalizerInterface, SupportedTypes, SupportedTypesInterface, UnwrappingDenormalizer,
};
use php2rs_rustfony_serializer::{
    Component, Context, Link, SerializerAwareInterface, SerializerComponent,
};

const OBJECT_DUMMY: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\ObjectDummy";

/// The mock `Serializer`: `denormalize()` records its data and gives back
/// `result`.
#[derive(Debug)]
struct MockSerializer {
    result: Value,
    calls: Mutex<Vec<Value>>,
}

impl MockSerializer {
    fn new(result: Value) -> Arc<Self> {
        Arc::new(Self {
            result,
            calls: Mutex::new(Vec::new()),
        })
    }
}

impl SupportedTypesInterface for MockSerializer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        Vec::new()
    }
}

impl DenormalizerInterface for MockSerializer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> php2rs_rustfony_serializer::Result<Value> {
        self.calls.lock().unwrap().push(data);
        Ok(self.result.clone())
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        _ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> php2rs_rustfony_serializer::Result<bool> {
        Ok(false)
    }
}

impl SerializerComponent for MockSerializer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Serializer".to_owned()
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

fn property(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .unwrap()
        .properties()
        .get(&name.into())
        .cloned()
        .unwrap_or(Value::Null)
}

#[test]
fn testSupportsNormalization() {
    let denormalizer = UnwrappingDenormalizer::default();
    denormalizer.set_serializer(Link::Strong(MockSerializer::new(Value::Null) as Component));

    let supports = |context: PhpArray| {
        denormalizer
            .supports_denormalization(
                &Value::Array(PhpArray::new()),
                "stdClass",
                Some("any"),
                &context,
            )
            .unwrap()
    };
    assert!(supports(php_array![UNWRAP_PATH => "[baz][inner]"]));
    assert!(!supports(
        php_array![UNWRAP_PATH => "[baz][inner]", "unwrapped" => true]
    ));
    assert!(!supports(PhpArray::new()));
}

#[test]
fn testDenormalize() {
    let expected = StdClass::object(php_array!["foo" => "foo", "bar" => "bar", "baz" => true]);
    let serializer = MockSerializer::new(expected);
    let denormalizer = UnwrappingDenormalizer::default();
    denormalizer.set_serializer(Link::Strong(serializer.clone() as Component));

    let result = denormalizer
        .denormalize(
            Value::Array(php_array![
                "data" => php_array!["foo" => "foo", "bar" => "bar", "baz" => true]
            ]),
            OBJECT_DUMMY,
            Some("any"),
            &php_array![UNWRAP_PATH => "[data]"],
        )
        .unwrap();

    assert_eq!(
        *serializer.calls.lock().unwrap(),
        [Value::Array(
            php_array!["foo" => "foo", "bar" => "bar", "baz" => true]
        )]
    );
    assert_eq!(property(&result, "foo"), Value::from("foo"));
    assert_eq!(property(&result, "bar"), Value::from("bar"));
    assert_eq!(property(&result, "baz"), Value::Bool(true));
}

#[test]
fn testDenormalizeInvalidPath() {
    let serializer = MockSerializer::new(StdClass::object(PhpArray::new()));
    let denormalizer = UnwrappingDenormalizer::default();
    denormalizer.set_serializer(Link::Strong(serializer.clone() as Component));

    let object = denormalizer
        .denormalize(
            Value::Array(php_array![
                "data" => php_array!["foo" => "foo", "bar" => "bar", "baz" => true]
            ]),
            OBJECT_DUMMY,
            Some("any"),
            &php_array![UNWRAP_PATH => "[invalid]"],
        )
        .unwrap();

    assert_eq!(*serializer.calls.lock().unwrap(), [Value::Null]);
    assert_eq!(property(&object, "foo"), Value::Null);
    assert_eq!(property(&object, "bar"), Value::Null);
    assert_eq!(property(&object, "baz"), Value::Null);
}
