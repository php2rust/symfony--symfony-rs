//! Port of Symfony\Bridge\Doctrine\Tests\Form\DataTransformer\CollectionToArrayTransformerTest.
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/DataTransformer/CollectionToArrayTransformerTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::data_transformer::CollectionToArrayTransformer;
use php2rs_rustfony_doctrine_bridge::form::data_transformer::collection_to_array_transformer::READABLE_COLLECTION;
use php2rust_doctrine_orm::collection_object::ArrayCollectionObject;
use rstest::{fixture, rstest};
use symfony_form::data_transformer_interface::DataTransformerInterface;

#[fixture]
fn transformer() -> CollectionToArrayTransformer {
    CollectionToArrayTransformer
}

fn array() -> PhpArray {
    php_array![2 => "foo", 3 => "bar"]
}

#[track_caller]
fn assert_same(expected: &Value, actual: &Value) {
    assert!(
        expected.identical(actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `assertEquals(new ArrayCollection($elements), $actual)`.
#[track_caller]
fn assert_array_collection(elements: &PhpArray, actual: &Value) {
    let collection = ArrayCollectionObject::from_value(actual).expect("an ArrayCollection");
    assert_eq!(elements, &collection.lock().to_array());
}

#[rstest]
fn testTransform(transformer: CollectionToArrayTransformer) {
    assert_same(
        &Value::from(array()),
        &transformer
            .transform(&ArrayCollectionObject::value(array()))
            .unwrap(),
    );
}

/// This test is needed for cases when `getXxxs()` in the entity returns the
/// result of `$collection->toArray()`, in order to prevent modifications of
/// the inner collection.
///
/// See <https://github.com/symfony/symfony/pull/9308>
#[rstest]
fn testTransformArray(transformer: CollectionToArrayTransformer) {
    assert_same(
        &Value::from(array()),
        &transformer.transform(&Value::from(array())).unwrap(),
    );
}

#[rstest]
fn testTransformNull(transformer: CollectionToArrayTransformer) {
    assert_same(
        &Value::from(PhpArray::new()),
        &transformer.transform(&Value::Null).unwrap(),
    );
}

#[rstest]
fn testTransformExpectsArrayOrCollection(transformer: CollectionToArrayTransformer) {
    let error = transformer.transform(&Value::from("Foo")).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Form\\Exception\\TransformationFailedException"));
}

/// The anonymous `ReadableCollection` of the test: `toArray()` and
/// `count()` answer, the other methods are empty.
#[derive(Debug)]
struct AnonymousReadableCollection(PhpArray);

impl PhpObject for AnonymousReadableCollection {
    #[expect(clippy::unnecessary_literal_bound, reason = "the trait's signature")]
    fn class(&self) -> &str {
        "Doctrine\\Common\\Collections\\ReadableCollection@anonymous"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == READABLE_COLLECTION
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name {
            "toArray" => Some(Ok(Value::from(self.0.clone()))),
            "count" => Some(Ok(Value::Int(i64::try_from(self.0.len()).unwrap()))),
            _ => Some(Ok(Value::Null)),
        }
    }
}

#[rstest]
fn testTransformReadableCollection(transformer: CollectionToArrayTransformer) {
    let collection = Value::new_object(AnonymousReadableCollection(array()));
    assert_same(
        &Value::from(array()),
        &transformer.transform(&collection).unwrap(),
    );
}

#[rstest]
fn testReverseTransform(transformer: CollectionToArrayTransformer) {
    assert_array_collection(
        &array(),
        &transformer
            .reverse_transform(&Value::from(array()))
            .unwrap(),
    );
}

#[rstest]
fn testReverseTransformEmpty(transformer: CollectionToArrayTransformer) {
    assert_array_collection(
        &PhpArray::new(),
        &transformer.reverse_transform(&Value::from("")).unwrap(),
    );
}

#[rstest]
fn testReverseTransformNull(transformer: CollectionToArrayTransformer) {
    assert_array_collection(
        &PhpArray::new(),
        &transformer.reverse_transform(&Value::Null).unwrap(),
    );
}
