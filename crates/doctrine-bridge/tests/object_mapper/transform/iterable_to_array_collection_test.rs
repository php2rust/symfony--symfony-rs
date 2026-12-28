//! Port of `IterableToArrayCollectionTest`, with its fixtures `ClassA`,
//! `ClassB` and `ClassC`.
//!
//! Upstream: symfony/doctrine-bridge Tests/ObjectMapper/Transform/IterableToArrayCollectionTest.php Tests/Fixtures/ObjectMapper/IterableToArrayCollection/ClassA.php Tests/Fixtures/ObjectMapper/IterableToArrayCollection/ClassB.php Tests/Fixtures/ObjectMapper/IterableToArrayCollection/ClassC.php

use std::sync::{Arc, Mutex, Once, OnceLock};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, ParameterInfo, PropertyInfo};
use php2rs_compatibility_tools::value::value::same_object;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_doctrine_bridge::object_mapper::transform::IterableToArrayCollection;
use php2rust_doctrine_orm::collection_object::ArrayCollectionObject;
use symfony_object_mapper::exception::Result;
use symfony_object_mapper::php::{self, Attribute, Attributes};
use symfony_object_mapper::transform::MapCollection;
use symfony_object_mapper::{ObjectMapper, ObjectMapperInterface, Target};

use crate::user_classes::{new, read, with_promoted};

const COLLECTION: &str = "Doctrine\\Common\\Collections\\Collection";
const MAP: &str = "Symfony\\Component\\ObjectMapper\\Attribute\\Map";

fn class(short: &str) -> String {
    format!(
        "Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\ObjectMapper\\IterableToArrayCollection\\{short}"
    )
}

/// The three fixtures.
fn declare() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        php::declare(with_promoted(
            ClassInfo::new(&class("ClassA")).property(PropertyInfo::new("value").typed("string")),
            vec![ParameterInfo::new("value").typed("string")],
        ));
        let transform =
            IterableToArrayCollection::new(MapCollection::new(None, Some(&class("ClassA"))));
        let map = Attribute::new(MAP, php_array!["transform" => Value::new_object(transform)]);
        for (short, attributes) in [("ClassB", vec![map]), ("ClassC", Vec::new())] {
            php::declare(
                with_promoted(
                    ClassInfo::new(&class(short))
                        .property(PropertyInfo::new("collection").typed(COLLECTION)),
                    vec![
                        ParameterInfo::new("collection")
                            .typed(COLLECTION)
                            .optional(collection([])),
                    ],
                )
                .attributes(Attributes {
                    properties: vec![("collection".to_owned(), attributes)],
                    ..Attributes::default()
                }),
            );
        }
    });
}

/// `new ArrayCollection([...$items])`.
fn collection<const N: usize>(items: [Value; N]) -> Value {
    ArrayCollectionObject::value(PhpArray::list(items))
}

/// `new ClassA($value)`.
fn class_a(value: &str) -> Object {
    new(&class("ClassA"), &[Value::from(value)])
}

/// The `value` of each object of a collection.
fn values(collection: &Value) -> Vec<Value> {
    let collection = ArrayCollectionObject::from_value(collection).expect("an ArrayCollection");
    let items = collection.lock().to_array();
    items.values().map(|item| read(item, "value")).collect()
}

#[test]
fn testMapCollectionWithTargetClass() {
    declare();
    let items = collection([Value::Object(class_a("a")), Value::Object(class_a("b"))]);
    let source = new(&class("ClassB"), &[items]);

    let mapper = ObjectMapper::new();
    let target = mapper.map(&source, Target::Class(class("ClassC"))).unwrap();

    assert_eq!(class("ClassC"), target.class());
    assert_eq!(
        vec![Value::from("a"), Value::from("b")],
        values(&read(&Value::Object(target), "collection"))
    );
}

/// The mapper that keeps its sources.
#[derive(Default)]
struct RecordingMapper {
    sources: Mutex<Vec<Object>>,
    mapper: OnceLock<Arc<ObjectMapper>>,
}

impl ObjectMapperInterface for RecordingMapper {
    fn map(&self, source: &Object, target: Target) -> Result<Object> {
        self.sources.lock().unwrap().push(Arc::clone(source));
        self.mapper.get().expect("a mapper").map(source, target)
    }
}

#[test]
fn testElementsAreMappedByTheOwningMapper() {
    declare();
    let mapper = Arc::new(RecordingMapper::default());
    let inner = ObjectMapper::new().with_object_mapper(Arc::clone(&mapper) as _);
    assert!(mapper.mapper.set(inner).is_ok());

    let (a, b) = (class_a("a"), class_a("b"));
    let items = collection([Value::Object(Arc::clone(&a)), Value::Object(Arc::clone(&b))]);
    let source = new(&class("ClassB"), &[items]);
    mapper.map(&source, Target::Class(class("ClassC"))).unwrap();

    let sources = mapper.sources.lock().unwrap();
    assert!(
        sources.len() == 3
            && [&source, &a, &b]
                .iter()
                .zip(sources.iter())
                .all(|(expected, actual)| same_object(expected, actual)),
        "{sources:?}"
    );
}

/// `throw new \LogicException('This mapper should not be used.')`.
struct UnusedMapper;

impl ObjectMapperInterface for UnusedMapper {
    fn map(&self, _source: &Object, _target: Target) -> Result<Object> {
        panic!("This mapper should not be used.")
    }
}

/// `assertNotSame($transform, ...)`: the Rust method gives a new value.
#[test]
fn testWithObjectMapperLeavesTheOriginalInstanceUntouched() {
    declare();
    let transform =
        IterableToArrayCollection::new(MapCollection::new(None, Some(&class("ClassA"))));
    let _other = transform.with_object_mapper(Arc::new(UnusedMapper));

    let result = transform
        .invoke(&Value::from(php_array![Value::Object(class_a("a"))]))
        .unwrap();

    assert_eq!(vec![Value::from("a")], values(&result));
}
