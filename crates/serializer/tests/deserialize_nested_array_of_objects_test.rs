//! DeserializeNestedArrayOfObjectsTest.php at symfony/serializer. The
//! classes the test file declares (Zoo, Animal, ...) are recorded in
//! tests/data/fixtures.json.
//!
//! Upstream: symfony/serializer Tests/DeserializeNestedArrayOfObjectsTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::encoder::JsonEncoder;
use php2rs_rustfony_serializer::normalizer::abstract_normalizer::OBJECT_TO_POPULATE;
use php2rs_rustfony_serializer::normalizer::abstract_object_normalizer::DEEP_OBJECT_TO_POPULATE;
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, ObjectNormalizer, ObjectNormalizerArgs,
};
use php2rs_rustfony_serializer::{Serializer, SerializerInterface};
use rstest::rstest;
use symfony_property_info::extractor::PhpDocExtractor;

use crate::declared;

fn serializer() -> Arc<Serializer> {
    declared::declare();
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        property_type_extractor: Some(Arc::new(PhpDocExtractor::default())),
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    Serializer::new(
        vec![Arc::new(normalizer), Arc::new(ArrayDenormalizer::default())],
        vec![Arc::new(JsonEncoder::default())],
        PhpArray::new(),
    )
    .unwrap()
}

fn deserialize(json: &str, class: &str, context: &PhpArray) -> Value {
    serializer()
        .deserialize(&Value::from(json), &declared::class(class), "json", context)
        .unwrap()
}

fn object(value: &Value) -> &Object {
    value.as_object().expect("an object")
}

fn item<'a>(value: &'a Value, key: &Key) -> &'a Value {
    value
        .as_array()
        .expect("an array")
        .get(key)
        .expect("the key")
}

fn count(value: &Value) -> usize {
    value.as_array().expect("an array").len()
}

fn is_animal(value: &Value) -> bool {
    object(value).instance_of(&declared::class("Animal"))
}

const ANIMALS_JSON: &str = r#"{
    "animals": [
        {"name": "Bug"}
    ]
}"#;

#[rstest]
#[case::from_property_phpdoc("Zoo")]
#[case::from_constructor_argument_phpdoc("ZooImmutable")]
fn testPropertyPhpDoc(#[case] class: &str) {
    let zoo = deserialize(ANIMALS_JSON, class, &PhpArray::new());
    let animals = declared::call(object(&zoo), "getAnimals", &[]);
    assert_eq!(1, count(&animals));
    assert!(is_animal(item(&animals, &Key::Int(0))));
}

#[test]
fn testDeepObjectToPopulateRebuildsTheItemsOfAList() {
    declared::declare();
    let zoo = declared::new(&declared::class("Zoo"), &[]);
    let cat = declared::new(&declared::class("Animal"), &[]);
    let dog = declared::new(&declared::class("Animal"), &[]);
    let list = Value::Array(php_array![
        Value::Object(cat.clone()),
        Value::Object(dog.clone())
    ]);
    declared::call(&zoo, "setAnimals", &[list]);
    declared::call(&cat, "setName", &[Value::from("Cat")]);
    declared::call(&dog, "setName", &[Value::from("Dog")]);

    deserialize(
        ANIMALS_JSON,
        "Zoo",
        &php_array![OBJECT_TO_POPULATE => Value::Object(zoo.clone()), DEEP_OBJECT_TO_POPULATE => true],
    );

    let animals = declared::call(&zoo, "getAnimals", &[]);
    assert_eq!(1, count(&animals));
    let first = object(item(&animals, &Key::Int(0)));
    assert!(!Arc::ptr_eq(first, &cat));
    assert_eq!(Value::from("Bug"), declared::call(first, "getName", &[]));
    assert_eq!(Value::from("Cat"), declared::call(&cat, "getName", &[]));
    assert_eq!(Value::from("Dog"), declared::call(&dog, "getName", &[]));
}

#[test]
fn testDeepObjectToPopulateReusesTheItemsOfAKeyedCollection() {
    declared::declare();
    let zoo = declared::new(&declared::class("ZooWithKeyTypes"), &[]);
    let animal = declared::new(&declared::class("Animal"), &[]);
    let keyed = Value::Array(php_array!["animal1" => Value::Object(animal.clone())]);
    engine::write_property(&zoo, "animalsString", keyed).unwrap();

    deserialize(
        r#"{
    "animalsString": {
        "animal1": {"name": "Bug"}
    }
}"#,
        "ZooWithKeyTypes",
        &php_array![OBJECT_TO_POPULATE => Value::Object(zoo.clone()), DEEP_OBJECT_TO_POPULATE => true],
    );

    let animals = declared::get(&zoo, "animalsString");
    assert_eq!(1, count(&animals));
    assert!(Arc::ptr_eq(
        &animal,
        object(item(&animals, &Key::from("animal1")))
    ));
    assert_eq!(Value::from("Bug"), declared::call(&animal, "getName", &[]));
}

#[test]
fn testPropertyPhpDocWithKeyTypes() {
    let zoo = deserialize(
        r#"{
    "animalsInt": [
        {"name": "Bug"}
    ],
    "animalsString": {
        "animal1": {"name": "Bug"}
    },
    "animalsUnion": {
        "animal2": {"name": "Bug"},
        "2": {"name": "Dog"}
    },
    "animalsGenerics": {
        "animal3": {"name": "Bug"},
        "3": {"name": "Dog"}
    }
}"#,
        "ZooWithKeyTypes",
        &PhpArray::new(),
    );
    let zoo = object(&zoo);

    let animals_int = declared::get(zoo, "animalsInt");
    assert_eq!(1, count(&animals_int));
    assert!(is_animal(item(&animals_int, &Key::Int(0))));

    let animals_string = declared::get(zoo, "animalsString");
    assert_eq!(1, count(&animals_string));
    assert!(is_animal(item(&animals_string, &Key::from("animal1"))));

    let animals_union = declared::get(zoo, "animalsUnion");
    assert_eq!(2, count(&animals_union));
    assert!(is_animal(item(&animals_union, &Key::from("animal2"))));
    assert!(is_animal(item(&animals_union, &Key::Int(2))));

    let animals_generics = declared::get(zoo, "animalsGenerics");
    assert_eq!(2, count(&animals_generics));
    assert!(is_animal(item(&animals_generics, &Key::from("animal3"))));
    assert!(is_animal(item(&animals_generics, &Key::Int(3))));
}

#[test]
fn testNestedArrayWithStringKeyUnderList() {
    let bar = deserialize(
        r#"{
    "foos": [{"operators": {"something": [{"name": "Bug"}]}}]
}"#,
        "BarWithNestedKeyTypes",
        &PhpArray::new(),
    );
    let foos = declared::get(object(&bar), "foos");
    assert_eq!(1, count(&foos));
    let foo = item(&foos, &Key::Int(0));
    assert!(object(foo).instance_of(&declared::class("FooWithStringKeyedList")));
    let operators = declared::get(object(foo), "operators");
    assert_eq!(1, count(&operators));
    let something = item(&operators, &Key::from("something"));
    assert_eq!(1, count(something));
    let animal = item(something, &Key::Int(0));
    assert!(is_animal(animal));
    assert_eq!(
        Value::from("Bug"),
        declared::call(object(animal), "getName", &[])
    );
}
