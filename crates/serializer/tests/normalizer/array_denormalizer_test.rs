//! ArrayDenormalizerTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Normalizer/ArrayDenormalizerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactory;
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::normalizer::array_denormalizer::ArrayDenormalizer;
use php2rs_rustfony_serializer::normalizer::{
    COLLECT_DENORMALIZATION_ERRORS, COLLECT_EXTRA_ATTRIBUTES_ERRORS, DenormalizerAwareInterface,
    DenormalizerInterface, ObjectNormalizer, ObjectNormalizerArgs, SupportedTypes,
    SupportedTypesInterface,
};
use php2rs_rustfony_serializer::{
    Component, Context, Link, Result, Serializer, SerializerComponent,
};
use symfony_property_info::TypeValue;
use symfony_type_info::Type;

use crate::declared;
use crate::normalizer::support::expect_error;

const ARRAY_DUMMY: &str = "Symfony\\Component\\Serializer\\Tests\\Normalizer\\ArrayDummy";

/// `new ArrayDummy($foo, $bar)`.
fn array_dummy(foo_value: &Value, bar: &Value) -> Value {
    let mut properties = PhpArray::new();
    properties.insert(Key::from("foo"), foo_value.clone());
    properties.insert(Key::from("bar"), bar.clone());
    Value::new_object(GenericObject::new(ARRAY_DUMMY, properties))
}

fn foo_bar(foo_value: &str, bar: &str) -> Value {
    let mut array = PhpArray::new();
    array.insert(Key::from("foo"), Value::from(foo_value));
    array.insert(Key::from("bar"), Value::from(bar));
    Value::Array(array)
}

type DenormalizeFn = dyn Fn(Value, &Context) -> Value + Send + Sync;
type SupportsFn = dyn Fn(&Value, &str, Option<&str>, &Context) -> bool + Send + Sync;

/// A mock of `DenormalizerInterface`: the callbacks answer, and the calls
/// are counted.
struct NestedDenormalizer {
    denormalize: Box<DenormalizeFn>,
    supports: Box<SupportsFn>,
    denormalize_calls: Mutex<usize>,
    supports_calls: Mutex<usize>,
}

impl std::fmt::Debug for NestedDenormalizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NestedDenormalizer")
    }
}

impl NestedDenormalizer {
    fn new(
        denormalize: impl Fn(Value, &Context) -> Value + Send + Sync + 'static,
        supports: impl Fn(&Value, &str, Option<&str>, &Context) -> bool + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            denormalize: Box::new(denormalize),
            supports: Box::new(supports),
            denormalize_calls: Mutex::new(0),
            supports_calls: Mutex::new(0),
        })
    }

    /// `createStub(DenormalizerInterface::class)`: returns `null` and
    /// `false`.
    fn stub() -> Arc<Self> {
        Self::new(|_, _| Value::Null, |_, _, _, _| false)
    }

    fn denormalize_calls(&self) -> usize {
        *self
            .denormalize_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn supports_calls(&self) -> usize {
        *self
            .supports_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl SupportedTypesInterface for NestedDenormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        Vec::new()
    }
}

impl DenormalizerInterface for NestedDenormalizer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        *self
            .denormalize_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner) += 1;
        Ok((self.denormalize)(data, context))
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        *self
            .supports_calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner) += 1;
        Ok((self.supports)(data, ty, format, context))
    }
}

impl SerializerComponent for NestedDenormalizer {
    fn debug_type(&self) -> String {
        "DenormalizerInterface".to_owned()
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}

fn denormalizer_with(nested: &Arc<NestedDenormalizer>) -> ArrayDenormalizer {
    let denormalizer = ArrayDenormalizer::new();
    denormalizer.set_denormalizer(Link::Strong(Arc::clone(nested) as Component));
    denormalizer
}

fn list(items: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(items))
}

/// A recorder of the contexts the nested denormalizer gets; it returns
/// the data.
fn context_recorder() -> (Arc<NestedDenormalizer>, Arc<Mutex<Vec<Context>>>) {
    let contexts = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&contexts);
    let nested = NestedDenormalizer::new(
        move |data, context| {
            recorded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(context.clone());
            data
        },
        |_, _, _, _| false,
    );
    (nested, contexts)
}

#[test]
fn testDenormalize() {
    let series = Arc::new(Mutex::new(vec![
        (
            foo_bar("one", "two"),
            array_dummy(&"one".into(), &"two".into()),
        ),
        (
            foo_bar("three", "four"),
            array_dummy(&"three".into(), &"four".into()),
        ),
    ]));
    let calls = Arc::clone(&series);
    let nested = NestedDenormalizer::new(
        move |data, _| {
            let (expected, result) = calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(0);
            assert_eq!(expected, data);
            result
        },
        |_, _, _, _| false,
    );
    let denormalizer = denormalizer_with(&nested);
    let result = denormalizer
        .denormalize(
            list(vec![foo_bar("one", "two"), foo_bar("three", "four")]),
            &format!("{ARRAY_DUMMY}[]"),
            None,
            &PhpArray::new(),
        )
        .unwrap();

    assert!(loose_equals(
        &list(vec![
            array_dummy(&"one".into(), &"two".into()),
            array_dummy(&"three".into(), &"four".into()),
        ]),
        &result
    ));
    assert_eq!(nested.denormalize_calls(), 2);
}

#[test]
fn testDenormalizeSplitsObjectToPopulatePerItem() {
    let first = array_dummy(&"one".into(), &"two".into());
    let nested_value = list(vec![array_dummy(&"three".into(), &"four".into())]);
    let (nested, contexts) = context_recorder();
    let denormalizer = denormalizer_with(&nested);

    let mut data = PhpArray::new();
    for key in ["a", "b", "c", "d"] {
        data.insert(Key::from(key), Value::Array(PhpArray::new()));
    }
    let mut objects = PhpArray::new();
    objects.insert(Key::from("a"), first.clone());
    objects.insert(Key::from("b"), nested_value.clone());
    objects.insert(Key::from("c"), Value::from("scalar"));
    let mut context = PhpArray::new();
    context.insert(Key::from("object_to_populate"), Value::Array(objects));

    denormalizer
        .denormalize(
            Value::Array(data),
            &format!("{ARRAY_DUMMY}[]"),
            None,
            &context,
        )
        .unwrap();

    assert_eq!(nested.denormalize_calls(), 4);
    let contexts = contexts.lock().unwrap_or_else(PoisonError::into_inner);
    let key = Key::from("object_to_populate");
    assert_eq!(contexts[0].get(&key), Some(&first));
    assert_eq!(contexts[1].get(&key), Some(&nested_value));
    assert!(contexts[2].get(&key).is_none());
    assert!(contexts[3].get(&key).is_none());
}

#[test]
fn testDenormalizeKeepsObjectToPopulateOutOfListItems() {
    let (nested, contexts) = context_recorder();
    let denormalizer = denormalizer_with(&nested);
    let mut context = PhpArray::new();
    context.insert(
        Key::from("object_to_populate"),
        list(vec![
            array_dummy(&"one".into(), &"two".into()),
            array_dummy(&"three".into(), &"four".into()),
        ]),
    );

    denormalizer
        .denormalize(
            list(vec![
                Value::Array(PhpArray::new()),
                Value::Array(PhpArray::new()),
            ]),
            &format!("{ARRAY_DUMMY}[]"),
            None,
            &context,
        )
        .unwrap();

    assert_eq!(nested.denormalize_calls(), 2);
    let contexts = contexts.lock().unwrap_or_else(PoisonError::into_inner);
    let key = Key::from("object_to_populate");
    assert!(contexts[0].get(&key).is_none());
    assert!(contexts[1].get(&key).is_none());
}

#[test]
fn testSupportsValidArray() {
    let nested = NestedDenormalizer::new(
        |_, _| Value::Null,
        |data, ty, format, context| {
            let mut expected_context = PhpArray::new();
            expected_context.insert(Key::from("con"), Value::from("text"));
            assert_eq!(*data, foo_bar("one", "two"));
            assert_eq!(ty, ARRAY_DUMMY);
            assert_eq!(format, Some("json"));
            assert_eq!(*context, expected_context);
            true
        },
    );
    let denormalizer = denormalizer_with(&nested);
    let mut context = PhpArray::new();
    context.insert(Key::from("con"), Value::from("text"));

    assert!(
        denormalizer
            .supports_denormalization(
                &list(vec![foo_bar("one", "two"), foo_bar("three", "four")]),
                &format!("{ARRAY_DUMMY}[]"),
                Some("json"),
                &context,
            )
            .unwrap()
    );
    assert_eq!(nested.supports_calls(), 1);
}

#[test]
fn testSupportsInvalidArray() {
    let denormalizer = denormalizer_with(&NestedDenormalizer::stub());

    assert!(
        !denormalizer
            .supports_denormalization(
                &list(vec![foo_bar("one", "two"), foo_bar("three", "four")]),
                "Symfony\\Component\\Serializer\\Tests\\Normalizer\\InvalidClass[]",
                None,
                &PhpArray::new(),
            )
            .unwrap()
    );
}

#[test]
fn testSupportsNoArray() {
    let denormalizer = denormalizer_with(&NestedDenormalizer::stub());

    assert!(
        !denormalizer
            .supports_denormalization(&foo_bar("one", "two"), ARRAY_DUMMY, None, &PhpArray::new())
            .unwrap()
    );
}

#[test]
fn testDenormalizeWithoutDenormalizer() {
    let array_denormalizer = ArrayDenormalizer::new();

    let error = array_denormalizer
        .denormalize(
            Value::Array(PhpArray::new()),
            "string[]",
            None,
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(error.is_a("BadMethodCallException"));
}

#[test]
fn testSupportsDenormalizationWithoutDenormalizer() {
    let array_denormalizer = ArrayDenormalizer::new();

    let error = array_denormalizer
        .supports_denormalization(
            &Value::Array(PhpArray::new()),
            "string[]",
            None,
            &PhpArray::new(),
        )
        .unwrap_err();
    assert!(error.is_a("BadMethodCallException"));
}

#[test]
fn testSupportsEmptyArray() {
    let nested = NestedDenormalizer::stub();
    let denormalizer = denormalizer_with(&nested);

    assert!(
        denormalizer
            .supports_denormalization(
                &Value::Array(PhpArray::new()),
                &format!("{ARRAY_DUMMY}[]"),
                None,
                &PhpArray::new(),
            )
            .unwrap()
    );
    assert_eq!(nested.supports_calls(), 0);
}

#[test]
fn testDenormalizeWithMixedAndTemplateKeyTypes() {
    let nested = NestedDenormalizer::new(
        |data, _| {
            let Value::Array(data) = data else {
                return Value::Null;
            };
            array_dummy(
                data.get(&Key::from("foo")).unwrap_or(&Value::Null),
                data.get(&Key::from("bar")).unwrap_or(&Value::Null),
            )
        },
        |_, _, _, _| false,
    );
    let denormalizer = denormalizer_with(&nested);
    let ty = format!("{ARRAY_DUMMY}[]");
    let key_type = |key_type: Type| {
        let mut context = PhpArray::new();
        context.insert(
            Key::from("key_type"),
            Value::new_object(TypeValue(key_type)),
        );
        context
    };

    let mut input = PhpArray::new();
    input.insert(Key::from("a"), foo_bar("one", "two"));
    input.insert(Key::Int(0), foo_bar("three", "four"));
    let mut expected = PhpArray::new();
    expected.insert(Key::from("a"), array_dummy(&"one".into(), &"two".into()));
    expected.insert(Key::Int(0), array_dummy(&"three".into(), &"four".into()));
    let input = Value::Array(input);
    let expected = Value::Array(expected);

    for context in [
        key_type(Type::mixed()),
        key_type(Type::template("TKey", None)),
        key_type(Type::template(
            "TKey",
            Some(Type::union(vec![Type::int(), Type::string()]).unwrap()),
        )),
    ] {
        let result = denormalizer
            .denormalize(input.clone(), &ty, None, &context)
            .unwrap();
        assert!(loose_equals(&expected, &result));
    }

    let string_keys = key_type(Type::template("TKey", Some(Type::string())));
    let mut only_a = PhpArray::new();
    only_a.insert(Key::from("a"), foo_bar("one", "two"));
    let mut expected_a = PhpArray::new();
    expected_a.insert(Key::from("a"), array_dummy(&"one".into(), &"two".into()));
    let result = denormalizer
        .denormalize(Value::Array(only_a), &ty, None, &string_keys)
        .unwrap();
    assert!(loose_equals(&Value::Array(expected_a), &result));

    let mut int_key = PhpArray::new();
    int_key.insert(Key::Int(0), foo_bar("one", "two"));
    let error = denormalizer
        .denormalize(Value::Array(int_key), &ty, None, &string_keys)
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException"));
}

/// `new Serializer([new ArrayDenormalizer(), $normalizer])`.
fn array_and_object_serializer(args: ObjectNormalizerArgs) -> Arc<Serializer> {
    declared::declare();
    Serializer::new(
        vec![
            Arc::new(ArrayDenormalizer::default()),
            Arc::new(ObjectNormalizer::new(args).unwrap()),
        ],
        vec![],
        PhpArray::new(),
    )
    .unwrap()
}

fn array_dummy_class() -> String {
    declared::class("Normalizer\\ArrayDummy")
}

#[test]
fn testDenormalizeStopsOnceEnoughErrorsAreCollected() {
    let serializer = array_and_object_serializer(ObjectNormalizerArgs::default());
    let row = PhpArray::list(vec![Value::Array(PhpArray::new()); 10]);
    let data = PhpArray::list(vec![Value::Array(row); 10]);

    let error = expect_error(
        serializer.denormalize(
            data.into(),
            &format!("{}[][]", array_dummy_class()),
            None,
            &php_array![
                COLLECT_DENORMALIZATION_ERRORS => true,
                "_max_collected_denormalization_errors" => 7,
            ],
        ),
        "PartialDenormalizationException",
        None,
    );
    let partial = error.partial().unwrap();

    let paths: Vec<_> = partial
        .not_normalizable_errors
        .iter()
        .map(|error| {
            error
                .not_normalizable_value()
                .unwrap()
                .path
                .clone()
                .unwrap()
        })
        .collect();
    assert_eq!(
        vec![
            "[0][0].foo",
            "[0][0].bar",
            "[0][1].foo",
            "[0][1].bar",
            "[0][2].foo",
            "[0][2].bar",
            "[0][3].foo",
        ],
        paths
    );
    let data = partial.data.as_array().unwrap();
    assert_eq!(1, data.len());
    let first = data.get(&Key::Int(0)).and_then(Value::as_array);
    assert_eq!(Some(4), first.map(PhpArray::len));
}

#[test]
fn testDenormalizeCountsExtraAttributesErrorsTowardsTheLimit() {
    let serializer = array_and_object_serializer(ObjectNormalizerArgs {
        class_metadata_factory: Some(Arc::new(ClassMetadataFactory::new(Arc::new(
            AttributeLoader::default(),
        )))),
        ..ObjectNormalizerArgs::default()
    });
    let item = Value::Array(php_array!["foo" => 1, "bar" => 2, "baz" => 3]);

    let error = expect_error(
        serializer.denormalize(
            PhpArray::list(vec![item; 10]).into(),
            &format!("{}[]", array_dummy_class()),
            None,
            &php_array![
                "allow_extra_attributes" => false,
                COLLECT_EXTRA_ATTRIBUTES_ERRORS => true,
                "_max_collected_denormalization_errors" => 3,
            ],
        ),
        "PartialDenormalizationException",
        None,
    );
    let partial = error.partial().unwrap();

    let extra = partial.extra_attributes_error.as_ref().unwrap();
    assert_eq!(
        ["[0].baz", "[1].baz", "[2].baz"]
            .map(str::to_owned)
            .as_slice(),
        extra.get_extra_attributes().unwrap()
    );
    assert_eq!(3, partial.data.as_array().unwrap().len());
}
