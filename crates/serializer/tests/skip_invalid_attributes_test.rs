//! SkipInvalidAttributesTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/SkipInvalidAttributesTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactory;
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::name_converter::MetadataAwareNameConverter;
use php2rs_rustfony_serializer::normalizer::abstract_normalizer::SKIP_INVALID_ATTRIBUTES;
use php2rs_rustfony_serializer::normalizer::{
    ArrayDenormalizer, BackedEnumNormalizer, COLLECT_DENORMALIZATION_ERRORS, DenormalizerInterface,
    ObjectNormalizer, ObjectNormalizerArgs,
};
use php2rs_rustfony_serializer::{Result, Serializer};
use symfony_property_info::PropertyInfoExtractor;
use symfony_property_info::extractor::{PhpDocExtractor, ReflectionExtractor};

use crate::declared;
use crate::normalizer::support::{expect_error, serializer};

/// `self::SKIP`.
fn skip() -> PhpArray {
    php_array![SKIP_INVALID_ATTRIBUTES => true]
}

fn create_serializer(default_context: PhpArray) -> Arc<Serializer> {
    declared::declare();
    let factory = Arc::new(ClassMetadataFactory::new(Arc::new(
        AttributeLoader::default(),
    )));
    let extractor = PropertyInfoExtractor::new(
        vec![],
        vec![
            Arc::new(PhpDocExtractor::default()),
            Arc::new(ReflectionExtractor::default()),
        ],
        vec![],
        vec![],
        vec![],
    );
    let normalizer = ObjectNormalizer::new(ObjectNormalizerArgs {
        class_metadata_factory: Some(factory.clone()),
        name_converter: Some(Arc::new(MetadataAwareNameConverter::new(factory, None))),
        property_type_extractor: Some(Arc::new(extractor)),
        default_context,
        ..ObjectNormalizerArgs::default()
    })
    .unwrap();
    serializer(vec![
        Arc::new(ArrayDenormalizer::default()),
        Arc::new(BackedEnumNormalizer),
        Arc::new(normalizer),
    ])
}

/// `$this->createSerializer()->denormalize($data, $class::class, null,
/// $context)`.
fn denormalize(data: PhpArray, class: &str, context: &PhpArray) -> Result<Value> {
    create_serializer(PhpArray::new()).denormalize(
        data.into(),
        &declared::class(class),
        None,
        context,
    )
}

/// `$object->$property`.
fn read(object: &Value, property: &str) -> Value {
    declared::get(object.as_object().unwrap(), property)
}

const MISSING: &str = "Cannot create an instance of \"Symfony\\Component\\Serializer\\Tests\\SkipInvalidRequiredDummy\" from serialized data because its constructor requires the following parameters to be present : \"$page\".";

#[test]
fn testConstructorArgumentFallsBackToItsDefault() {
    let dummy = denormalize(
        php_array!["page" => "nope", "query" => "foo"],
        "SkipInvalidDummy",
        &skip(),
    )
    .unwrap();
    assert_eq!(Value::Int(1), read(&dummy, "page"));
    assert_eq!(Value::from("foo"), read(&dummy, "query"));
}

#[test]
fn testConstructorArgumentInsideACollectionFallsBackToItsDefault() {
    let basket = denormalize(
        php_array!["lines" => php_array![
            php_array!["quantity" => "nope"],
            php_array!["quantity" => 3],
        ]],
        "SkipInvalidBasket",
        &skip(),
    )
    .unwrap();
    let lines = read(&basket, "lines");
    let quantities: Vec<Value> = lines
        .as_array()
        .unwrap()
        .values()
        .map(|line| read(line, "quantity"))
        .collect();
    assert_eq!(vec![Value::Int(0), Value::Int(3)], quantities);
}

#[test]
fn testRenamedConstructorArgumentFallsBackToItsDefault() {
    let dummy = denormalize(
        php_array!["p" => "nope"],
        "SkipInvalidRenamedDummy",
        &skip(),
    )
    .unwrap();
    assert_eq!(Value::Int(7), read(&dummy, "page"));
}

#[test]
fn testConstructorArgumentFallsBackToTheDefaultConstructorArgumentsOption() {
    let mut defaults = PhpArray::new();
    defaults.insert(
        declared::class("SkipInvalidDummy").as_str(),
        Value::from(php_array!["page" => 42]),
    );
    let dummy = denormalize(
        php_array!["page" => "nope"],
        "SkipInvalidDummy",
        &php_array![
            SKIP_INVALID_ATTRIBUTES => true,
            "default_constructor_arguments" => defaults,
        ],
    )
    .unwrap();
    assert_eq!(Value::Int(42), read(&dummy, "page"));
}

#[test]
fn testNullableConstructorArgumentWithoutDefaultFallsBackToNull() {
    let dummy = denormalize(
        php_array!["page" => "nope"],
        "SkipInvalidNullableDummy",
        &skip(),
    )
    .unwrap();
    assert_eq!(Value::Null, read(&dummy, "page"));
}

#[test]
fn testRequiredConstructorArgumentIsReportedAsMissing() {
    expect_error(
        denormalize(
            php_array!["page" => "nope"],
            "SkipInvalidRequiredDummy",
            &skip(),
        ),
        "MissingConstructorArgumentsException",
        Some(MISSING),
    );
}

#[test]
fn testAbsentRequiredConstructorArgumentIsUnaffected() {
    expect_error(
        denormalize(PhpArray::new(), "SkipInvalidRequiredDummy", &skip()),
        "MissingConstructorArgumentsException",
        Some(MISSING),
    );
}

#[test]
fn testInvalidVariadicArgumentIsDropped() {
    let dummy = denormalize(
        php_array!["methods" => php_array!["GET", "nope", "OPTIONS"]],
        "SkipInvalidVariadicDummy",
        &skip(),
    )
    .unwrap();
    let cases: PhpArray = PhpArray::list(
        php2rs_rustfony_serializer::php::enum_cases(&declared::fixture("StringBackedEnumDummy"))
            .unwrap()
            .into_iter()
            .filter(|case| {
                let name = php2rs_compatibility_tools::value::reflection::engine::read_property(
                    case, "name",
                )
                .unwrap();
                name == Value::from("GET") || name == Value::from("OPTIONS")
            })
            .map(Value::Object),
    );
    assert_eq!(2, cases.len());
    assert!(Value::Array(cases).identical(&read(&dummy, "methods")));
}

#[test]
fn testPropertyKeepsItsDefault() {
    let dummy = denormalize(
        php_array!["page" => "nope", "query" => "foo"],
        "SkipInvalidPropertyDummy",
        &skip(),
    )
    .unwrap();
    assert_eq!(Value::Int(1), read(&dummy, "page"));
    assert_eq!(Value::from("foo"), read(&dummy, "query"));
}

#[test]
fn testPropertyWithoutDefaultStaysUninitialized() {
    let dummy = denormalize(
        php_array!["page" => "nope"],
        "SkipInvalidTypedPropertyDummy",
        &skip(),
    )
    .unwrap();
    let store = dummy.as_object().unwrap().property_store().unwrap();
    assert!(store.get("page").is_none());
}

#[test]
fn testValidValuesAreUnaffected() {
    for class in ["SkipInvalidDummy", "SkipInvalidPropertyDummy"] {
        let dummy = denormalize(php_array!["page" => 5, "query" => "foo"], class, &skip()).unwrap();
        assert_eq!(Value::Int(5), read(&dummy, "page"));
        assert_eq!(Value::from("foo"), read(&dummy, "query"));
    }
}

#[test]
fn testNoPartialDenormalizationExceptionIsThrown() {
    for class in ["SkipInvalidDummy", "SkipInvalidPropertyDummy"] {
        let dummy = denormalize(php_array!["page" => "nope"], class, &skip()).unwrap();
        assert_eq!(declared::class(class), dummy.as_object().unwrap().class());
    }
}

#[test]
fn testSkippedValuesAreNotCollectedAsErrors() {
    let dummy = denormalize(
        php_array!["page" => "nope", "query" => "foo"],
        "SkipInvalidDummy",
        &php_array![
            SKIP_INVALID_ATTRIBUTES => true,
            COLLECT_DENORMALIZATION_ERRORS => true,
        ],
    )
    .unwrap();
    assert_eq!(Value::Int(1), read(&dummy, "page"));
    assert_eq!(Value::from("foo"), read(&dummy, "query"));
}

#[test]
fn testRemainingErrorsAreStillCollected() {
    let error = expect_error(
        denormalize(
            php_array!["page" => "nope"],
            "SkipInvalidRequiredDummy",
            &php_array![
                SKIP_INVALID_ATTRIBUTES => true,
                COLLECT_DENORMALIZATION_ERRORS => true,
            ],
        ),
        "PartialDenormalizationException",
        None,
    );
    let messages: Vec<&str> = error
        .partial()
        .unwrap()
        .not_normalizable_errors
        .iter()
        .map(php2rs_rustfony_serializer::Error::get_message)
        .collect();
    assert_eq!(
        vec!["Failed to create object because the class misses the \"page\" property."],
        messages
    );
}

#[test]
fn testErrorsAreReportedWithoutTheOption() {
    expect_error(
        denormalize(
            php_array!["page" => "nope"],
            "SkipInvalidDummy",
            &PhpArray::new(),
        ),
        "NotNormalizableValueException",
        None,
    );
}

#[test]
fn testOptionCanBeSetInTheDefaultContext() {
    let serializer = create_serializer(skip());
    for class in ["SkipInvalidDummy", "SkipInvalidPropertyDummy"] {
        let dummy = serializer
            .denormalize(
                php_array!["page" => "nope"].into(),
                &declared::class(class),
                None,
                &PhpArray::new(),
            )
            .unwrap();
        assert_eq!(Value::Int(1), read(&dummy, "page"));
    }
}

#[test]
fn testAListWithAnInvalidElementIsSkippedWhenCollectingErrors() {
    let dummy = denormalize(
        php_array!["ids" => php_array![1, "nope"], "names" => php_array!["foo"]],
        "SkipInvalidListDummy",
        &php_array![
            SKIP_INVALID_ATTRIBUTES => true,
            COLLECT_DENORMALIZATION_ERRORS => true,
        ],
    )
    .unwrap();

    assert_eq!(Value::from(PhpArray::new()), read(&dummy, "ids"));
    assert_eq!(Value::from(php_array!["foo"]), read(&dummy, "names"));
}
