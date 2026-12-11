//! PropertyNormalizerTest.php at symfony/serializer: the tests on the
//! test file's `PropertyDummy`. The tests on the shared fixtures and the
//! feature traits wait for the recorded fixture classes.
//!
//! `PropertyDummy` is declared here as PHP reflects it; its objects keep
//! their properties in a property store.
//!
//! Upstream: symfony/serializer Tests/Normalizer/PropertyNormalizerTest.php

use std::sync::{Arc, Once};

use php_value::reflection::{
    ClassInfo, MethodInfo, PropertyInfo, PropertyKind, PropertyStore, Visibility,
};
use php_value::{Object, PhpArray, PhpObject, Value, php_array};
use symfony_serializer::normalizer::property_normalizer::{
    NORMALIZE_PRIVATE, NORMALIZE_PROTECTED, NORMALIZE_PUBLIC, NORMALIZE_VISIBILITY,
};
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, PropertyNormalizer, PropertyNormalizerArgs,
};
use symfony_type_info::class_table;

const PROPERTY_DUMMY: &str = "Symfony\\Component\\Serializer\\Tests\\Normalizer\\PropertyDummy";

/// `class PropertyDummy`.
fn property_dummy_class() -> ClassInfo {
    ClassInfo::new(PROPERTY_DUMMY)
        .property(
            PropertyInfo::new("outOfScope")
                .kind(PropertyKind::Static)
                .default_value(Value::from("out_of_scope")),
        )
        .property(PropertyInfo::new("foo"))
        .property(PropertyInfo::new("bar").visibility(Visibility::Private))
        .property(PropertyInfo::new("camelCase").visibility(Visibility::Protected))
        .method(MethodInfo::new("getBar"))
        .method(MethodInfo::new("setBar"))
        .method(MethodInfo::new("getCamelCase"))
        .method(MethodInfo::new("setCamelCase"))
}

/// An object of a declared class.
#[derive(Debug)]
struct Declared {
    info: ClassInfo,
    store: PropertyStore,
}

impl PhpObject for Declared {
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

fn new_property_dummy() -> Object {
    let info = property_dummy_class();
    php_value::value::new_object(Declared {
        store: PropertyStore::new(&info),
        info,
    })
}

fn declare() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        class_table::declare_class(property_dummy_class());
        symfony_serializer::php::register_class(PROPERTY_DUMMY, Arc::new(new_property_dummy));
    });
}

/// `createNormalizer()`.
fn normalizer() -> PropertyNormalizer {
    declare();
    PropertyNormalizer::new(PropertyNormalizerArgs::default()).unwrap()
}

/// `$obj->foo = 'foo'; $obj->setBar('bar'); $obj->setCamelCase('camelcase');`
fn filled_property_dummy() -> Value {
    let object = new_property_dummy();
    let store = object.property_store().unwrap();
    store.set("foo", Value::from("foo"));
    store.set("bar", Value::from("bar"));
    store.set("camelCase", Value::from("camelcase"));
    Value::Object(object)
}

fn normalize(data: &Value, context: &PhpArray) -> Value {
    normalizer().normalize(data, Some("any"), context).unwrap()
}

/// `assertEquals()` on arrays: keys in any order.
fn assert_equals(expected: PhpArray, actual: &Value) {
    let expected = Value::Array(expected);
    assert!(
        php_value::compare::loose_equals(&expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn testNormalize() {
    assert_equals(
        php_array!["foo" => "foo", "bar" => "bar", "camelCase" => "camelcase"],
        &normalize(&filled_property_dummy(), &PhpArray::new()),
    );
}

#[test]
fn testNormalizeObjectWithUnsetProperties() {
    declare();
    let object = new_property_dummy();
    object.property_store().unwrap().unset("foo");
    assert_equals(
        php_array!["bar" => Value::Null, "camelCase" => Value::Null],
        &normalize(&Value::Object(object), &PhpArray::new()),
    );
}

#[test]
fn testNormalizeOnlyPublic() {
    assert_equals(
        php_array!["foo" => "foo"],
        &normalize(
            &filled_property_dummy(),
            &php_array![NORMALIZE_VISIBILITY => NORMALIZE_PUBLIC],
        ),
    );
}

#[test]
fn testNormalizeOnlyProtected() {
    assert_equals(
        php_array!["camelCase" => "camelcase"],
        &normalize(
            &filled_property_dummy(),
            &php_array![NORMALIZE_VISIBILITY => NORMALIZE_PROTECTED],
        ),
    );
}

#[test]
fn testNormalizeOnlyPrivate() {
    assert_equals(
        php_array!["bar" => "bar"],
        &normalize(
            &filled_property_dummy(),
            &php_array![NORMALIZE_VISIBILITY => NORMALIZE_PRIVATE],
        ),
    );
}

#[test]
fn testNormalizePublicAndProtected() {
    assert_equals(
        php_array!["foo" => "foo", "camelCase" => "camelcase"],
        &normalize(
            &filled_property_dummy(),
            &php_array![NORMALIZE_VISIBILITY => NORMALIZE_PUBLIC | NORMALIZE_PROTECTED],
        ),
    );
}

#[test]
fn testDenormalize() {
    let obj = normalizer()
        .denormalize(
            Value::Array(php_array!["foo" => "foo", "bar" => "bar"]),
            PROPERTY_DUMMY,
            Some("any"),
            &PhpArray::new(),
        )
        .unwrap();
    let store = obj.as_object().unwrap().property_store().unwrap();
    assert_eq!(Some(Value::from("foo")), store.get("foo"));
    // `$obj->getBar()`
    assert_eq!(Some(Value::from("bar")), store.get("bar"));
}
