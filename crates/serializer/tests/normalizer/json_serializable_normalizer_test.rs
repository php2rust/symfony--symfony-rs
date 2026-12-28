//! JsonSerializableNormalizerTest.php at symfony/serializer, with the
//! tests of its `CircularReferenceTestTrait`.
//!
//! Upstream: symfony/serializer Tests/Normalizer/JsonSerializableNormalizerTest.php

use std::sync::{Arc, Mutex, Weak};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_serializer::exception::Class;
use php2rs_rustfony_serializer::normalizer::abstract_normalizer::CIRCULAR_REFERENCE_LIMIT;
use php2rs_rustfony_serializer::normalizer::{
    JsonSerializableNormalizer, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use php2rs_rustfony_serializer::php::{ArrayExt, Callback};
use php2rs_rustfony_serializer::serializer::Serializer;
use php2rs_rustfony_serializer::{
    Component, Context, Link, SerializerAwareInterface, SerializerComponent,
};
use symfony_type_info::class_table;

const JSON_SERIALIZABLE_DUMMY: &str =
    "Symfony\\Component\\Serializer\\Tests\\Fixtures\\JsonSerializableDummy";
const CIRCULAR_REFERENCE_DUMMY: &str =
    "Symfony\\Component\\Serializer\\Tests\\Fixtures\\JsonSerializableCircularReferenceDummy";

/// `JsonSerializableDummy` (`foo`, `bar`, `baz` and itself as `qux`) and
/// `JsonSerializableCircularReferenceDummy` (itself as `me`).
#[derive(Debug)]
struct Dummy {
    class: &'static str,
    this: Weak<Self>,
}

impl Dummy {
    /// A new object; its class is declared (`implements \JsonSerializable`)
    /// in the class table, where the `Serializer` looks for it.
    fn object(class: &'static str) -> Object {
        let mut info = ClassInfo::new(class);
        info.interfaces = vec!["JsonSerializable".to_owned()];
        class_table::declare_class(info);
        Arc::new_cyclic(|this| Self {
            class,
            this: this.clone(),
        })
    }

    fn this(&self) -> Value {
        self.this
            .upgrade()
            .map_or(Value::Null, |this| Value::Object(this))
    }
}

impl PhpObject for Dummy {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == "JsonSerializable"
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Ok(Value::Array(if self.class == JSON_SERIALIZABLE_DUMMY {
            php_array!["foo" => "a", "bar" => "b", "baz" => "c", "qux" => self.this()]
        } else {
            php_array!["me" => self.this()]
        })))
    }
}

type NormalizeFn = dyn Fn(&Value, Option<&str>, &Context) -> Value + Send + Sync;

/// The mock `JsonSerializerNormalizer` (a `SerializerInterface` and a
/// `NormalizerInterface`): `normalize()` runs a callback and counts its
/// calls.
struct SerializerNormalizer {
    normalize: Box<NormalizeFn>,
    calls: Mutex<usize>,
}

impl std::fmt::Debug for SerializerNormalizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JsonSerializerNormalizer")
    }
}

impl SerializerNormalizer {
    fn new(
        normalize: impl Fn(&Value, Option<&str>, &Context) -> Value + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            normalize: Box::new(normalize),
            calls: Mutex::new(0),
        })
    }

    fn calls(&self) -> usize {
        *self.calls.lock().unwrap()
    }
}

impl SupportedTypesInterface for SerializerNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        Vec::new()
    }
}

impl NormalizerInterface for SerializerNormalizer {
    fn normalize(
        &self,
        data: &Value,
        format: Option<&str>,
        context: &Context,
    ) -> php2rs_rustfony_serializer::Result<Value> {
        *self.calls.lock().unwrap() += 1;
        Ok((self.normalize)(data, format, context))
    }

    fn supports_normalization(
        &self,
        _data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> php2rs_rustfony_serializer::Result<bool> {
        Ok(false)
    }
}

impl SerializerComponent for SerializerNormalizer {
    fn debug_type(&self) -> String {
        "JsonSerializerNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

fn normalizer(default_context: &PhpArray) -> Arc<JsonSerializableNormalizer> {
    Arc::new(JsonSerializableNormalizer::new(None, None, default_context).unwrap())
}

fn stub() -> Link {
    Link::Strong(SerializerNormalizer::new(|_, _, _| Value::Null) as Component)
}

#[test]
fn testSupportNormalization() {
    let normalizer = normalizer(&PhpArray::new());
    normalizer.set_serializer(stub());

    let supports = |data: Value| {
        normalizer
            .supports_normalization(&data, None, &PhpArray::new())
            .unwrap()
    };
    assert!(supports(Value::Object(Dummy::object(
        JSON_SERIALIZABLE_DUMMY
    ))));
    assert!(!supports(StdClass::object(PhpArray::new())));
}

#[test]
fn testNormalize() {
    let serializer = SerializerNormalizer::new(|data, _, _| {
        let mut data = data.as_array().unwrap().clone();
        data.remove(&"qux".into());
        assert!(Value::Array(data).identical(&Value::Array(
            php_array!["foo" => "a", "bar" => "b", "baz" => "c"]
        )));
        Value::from("string_object")
    });
    let normalizer = normalizer(&PhpArray::new());
    normalizer.set_serializer(Link::Strong(serializer.clone() as Component));

    assert_eq!(
        normalizer
            .normalize(
                &Value::Object(Dummy::object(JSON_SERIALIZABLE_DUMMY)),
                None,
                &PhpArray::new()
            )
            .unwrap(),
        Value::from("string_object")
    );
    assert_eq!(serializer.calls(), 1);
}

#[test]
fn testCircularNormalize() {
    let normalizer = normalizer(&php_array![CIRCULAR_REFERENCE_LIMIT => 1]);
    let inner = Arc::downgrade(&normalizer);
    let error = Arc::new(Mutex::new(None));
    let seen = error.clone();
    let serializer = SerializerNormalizer::new(move |data, format, context| {
        let qux = data.as_array().unwrap().get_str("qux").unwrap().clone();
        if let Err(e) = inner.upgrade().unwrap().normalize(&qux, format, context) {
            *seen.lock().unwrap() = Some(e);
        }
        Value::from("string_object")
    });
    normalizer.set_serializer(Link::Strong(serializer.clone() as Component));

    let _ = normalizer.normalize(
        &Value::Object(Dummy::object(JSON_SERIALIZABLE_DUMMY)),
        None,
        &PhpArray::new(),
    );
    assert_eq!(serializer.calls(), 1);
    // PHPUnit's mock lets the exception out of the callback; here the
    // callback keeps it.
    let error = error.lock().unwrap().take().unwrap();
    assert_eq!(error.class, Class::CircularReference);
}

/// `getNormalizerForCircularReference($defaultContext)`: the normalizer
/// in a `Serializer`.
fn normalizer_for_circular_reference(default_context: &PhpArray) -> Arc<Serializer> {
    let normalizer = normalizer(default_context);
    Serializer::new(vec![normalizer as Component], Vec::new(), PhpArray::new()).unwrap()
}

#[test]
fn testUnableToNormalizeCircularReference() {
    let cases = [
        (PhpArray::new(), PhpArray::new(), 1),
        (
            php_array![CIRCULAR_REFERENCE_LIMIT => 2],
            PhpArray::new(),
            2,
        ),
        (
            php_array![CIRCULAR_REFERENCE_LIMIT => 2],
            php_array![CIRCULAR_REFERENCE_LIMIT => 3],
            3,
        ),
    ];
    for (default_context, context, expected_limit) in cases {
        let serializer = normalizer_for_circular_reference(&default_context);
        let object = Value::Object(Dummy::object(CIRCULAR_REFERENCE_DUMMY));
        let error = serializer.normalize(&object, None, &context).unwrap_err();
        assert_eq!(error.class, Class::CircularReference);
        assert_eq!(
            error.message,
            format!(
                "A circular reference has been detected when serializing the object of class \"{CIRCULAR_REFERENCE_DUMMY}\" (configured limit: {expected_limit})."
            )
        );
    }
}

#[test]
fn testCircularReferenceHandler() {
    let serializer = normalizer_for_circular_reference(&PhpArray::new());
    let object = Value::Object(Dummy::object(CIRCULAR_REFERENCE_DUMMY));

    let context = php_array![
        "circular_reference_handler" => Callback::object(|arguments| {
            let actual = arguments[0].as_object().unwrap();
            assert_eq!(actual.class(), CIRCULAR_REFERENCE_DUMMY);
            assert_eq!(arguments[1], Value::from("test"));
            assert!(arguments[2].as_array().unwrap().get_str("foo").is_some());
            Ok(Value::from(actual.class()))
        }),
        "foo" => "bar",
    ];
    assert_eq!(
        serializer
            .normalize(&object, Some("test"), &context)
            .unwrap(),
        Value::Array(php_array!["me" => CIRCULAR_REFERENCE_DUMMY])
    );
}

#[test]
fn testInvalidDataThrowException() {
    let normalizer = normalizer(&PhpArray::new());
    normalizer.set_serializer(stub());

    let error = normalizer
        .normalize(&StdClass::object(PhpArray::new()), None, &PhpArray::new())
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        error.message,
        "The object must implement \"JsonSerializable\"."
    );
}
