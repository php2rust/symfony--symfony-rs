//! ConstraintViolationListNormalizerTest.php at symfony/serializer. The
//! lists are the validator's `ConstraintViolationList` as PHP objects.
//!
//! Upstream: symfony/serializer Tests/Normalizer/ConstraintViolationListNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_serializer::mapping::ClassMetadata;
use php2rs_rustfony_serializer::mapping::factory::ClassMetadataFactory;
use php2rs_rustfony_serializer::mapping::loader::{AttributeLoader, LoaderInterface};
use php2rs_rustfony_serializer::name_converter::{
    CamelCaseToSnakeCaseNameConverter, MetadataAwareNameConverter, NameConverterInterface,
};
use php2rs_rustfony_serializer::normalizer::constraint_violation_list_normalizer::PAYLOAD_FIELDS;
use php2rs_rustfony_serializer::normalizer::{
    ConstraintViolationListNormalizer, NormalizerInterface,
};
use symfony_validator::constraint_violation_list::ListObject;
use symfony_validator::constraints::Common;
use symfony_validator::constraints::not_null::NotNull;
use symfony_validator::{ConstraintRef, ConstraintViolation, ConstraintViolationList};

use crate::fixtures::{DUMMY_CLASS_ONE, DUMMY_CLASS_TWO, declare_dummy_classes, new_dummy_class};

/// `new ConstraintViolation($message, $messageTemplate, $parameters,
/// $root, $propertyPath, $invalidValue, null, $code, $constraint)`.
fn violation(
    message: &str,
    template: &str,
    parameters: PhpArray,
    root: Value,
    property_path: &str,
    code: Option<&str>,
    constraint: Option<ConstraintRef>,
) -> Arc<ConstraintViolation> {
    Arc::new(
        ConstraintViolation::new(
            message,
            Some(PhpString::from(template)),
            parameters,
            root,
            Some(property_path.to_owned()),
            Value::from(""),
        )
        .with_code(code.map(str::to_owned))
        .with_constraint(constraint),
    )
}

/// `new ConstraintViolationList($violations)`.
fn list(violations: Vec<Arc<ConstraintViolation>>) -> Value {
    ListObject::value(ConstraintViolationList::from_violations(violations))
}

fn normalize(normalizer: &ConstraintViolationListNormalizer, data: &Value) -> Value {
    normalizer.normalize(data, None, &PhpArray::new()).unwrap()
}

fn metadata_aware_name_converter(classes: &[&str]) -> Arc<dyn NameConverterInterface> {
    declare_dummy_classes();
    let attribute_loader = Arc::new(AttributeLoader::default());
    for class in classes {
        attribute_loader
            .load_class_metadata(&mut ClassMetadata::new(class, None))
            .unwrap();
    }
    Arc::new(MetadataAwareNameConverter::new(
        Arc::new(ClassMetadataFactory::new(attribute_loader)),
        None,
    ))
}

#[test]
fn testSupportsNormalization() {
    let normalizer = ConstraintViolationListNormalizer::default();
    assert!(
        normalizer
            .supports_normalization(
                &ListObject::value(ConstraintViolationList::new()),
                None,
                &PhpArray::new()
            )
            .unwrap()
    );
    assert!(
        !normalizer
            .supports_normalization(
                &Value::new_object(StdClass::from_array(PhpArray::new())),
                None,
                &PhpArray::new()
            )
            .unwrap()
    );
}

#[test]
fn testNormalize() {
    let list = list(vec![
        violation(
            "a",
            "b",
            php_array!["value" => "foo"],
            Value::from("c"),
            "d",
            Some("f"),
            None,
        ),
        violation(
            "1",
            "2",
            PhpArray::new(),
            Value::from("3"),
            "4",
            Some("6"),
            None,
        ),
    ]);

    let expected = php_array![
        "type" => "https://symfony.com/errors/validation",
        "title" => "Validation Failed",
        "detail" => "d: a\n4: 1",
        "violations" => php_array![
            php_array![
                "propertyPath" => "d",
                "title" => "a",
                "template" => "b",
                "type" => "urn:uuid:f",
                "parameters" => php_array!["value" => "foo"],
            ],
            php_array![
                "propertyPath" => "4",
                "title" => "1",
                "template" => "2",
                "type" => "urn:uuid:6",
                "parameters" => PhpArray::new(),
            ],
        ],
    ];

    assert_equals(
        &Value::Array(expected),
        &normalize(&ConstraintViolationListNormalizer::default(), &list),
    );
}

#[test]
fn testNormalizeWithNameConverter() {
    let normalizer = ConstraintViolationListNormalizer::new(
        PhpArray::new(),
        Some(Arc::new(CamelCaseToSnakeCaseNameConverter::new(None, true))),
    );

    let list = list(vec![
        violation(
            "too short",
            "a",
            PhpArray::new(),
            Value::from("3"),
            "shortDescription",
            None,
            None,
        ),
        violation(
            "too long",
            "b",
            PhpArray::new(),
            Value::from("3"),
            "product.shortDescription",
            None,
            None,
        ),
        violation(
            "error",
            "c",
            PhpArray::new(),
            Value::from("3"),
            "",
            None,
            None,
        ),
    ]);

    let expected = php_array![
        "type" => "https://symfony.com/errors/validation",
        "title" => "Validation Failed",
        "detail" => "short_description: too short\nproduct.short_description: too long\nerror",
        "violations" => php_array![
            php_array![
                "propertyPath" => "short_description",
                "title" => "too short",
                "template" => "a",
                "parameters" => PhpArray::new(),
            ],
            php_array![
                "propertyPath" => "product.short_description",
                "title" => "too long",
                "template" => "b",
                "parameters" => PhpArray::new(),
            ],
            php_array![
                "propertyPath" => "",
                "title" => "error",
                "template" => "c",
                "parameters" => PhpArray::new(),
            ],
        ],
    ];

    assert_equals(&Value::Array(expected), &normalize(&normalizer, &list));
}

#[test]
fn testNormalizeWithMetadataAwareNameConverter() {
    let normalizer = ConstraintViolationListNormalizer::new(
        PhpArray::new(),
        Some(metadata_aware_name_converter(&[DUMMY_CLASS_ONE])),
    );

    let list = list(vec![violation(
        "too long",
        "a",
        PhpArray::new(),
        new_dummy_class(DUMMY_CLASS_ONE),
        "code",
        None,
        None,
    )]);

    let expected = php_array![
        "type" => "https://symfony.com/errors/validation",
        "title" => "Validation Failed",
        "detail" => "identifier: too long",
        "violations" => php_array![php_array![
            "propertyPath" => "identifier",
            "title" => "too long",
            "template" => "a",
            "parameters" => PhpArray::new(),
        ]],
    ];

    assert_equals(&Value::Array(expected), &normalize(&normalizer, &list));
}

#[test]
fn testNormalizeWithMetadataAwareNameConverterAndNestedPath() {
    let normalizer = ConstraintViolationListNormalizer::new(
        PhpArray::new(),
        Some(metadata_aware_name_converter(&[
            DUMMY_CLASS_TWO,
            DUMMY_CLASS_ONE,
        ])),
    );

    let list = list(vec![violation(
        "too long",
        "a",
        PhpArray::new(),
        new_dummy_class(DUMMY_CLASS_TWO),
        "child.code",
        None,
        None,
    )]);

    let expected = php_array![
        "type" => "https://symfony.com/errors/validation",
        "title" => "Validation Failed",
        "detail" => "nested.identifier: too long",
        "violations" => php_array![php_array![
            "propertyPath" => "nested.identifier",
            "title" => "too long",
            "template" => "a",
            "parameters" => PhpArray::new(),
        ]],
    ];

    assert_equals(&Value::Array(expected), &normalize(&normalizer, &list));
}

#[test]
fn testNormalizePayloadFields() {
    // payloadFieldsProvider
    let cases: [(Value, Option<PhpArray>); 4] = [
        (
            Value::Array(php_array!["severity", "anotherField1"]),
            Some(php_array!["severity" => "warning"]),
        ),
        (
            Value::Null,
            Some(php_array!["severity" => "warning", "anotherField2" => "aValue"]),
        ),
        (
            Value::Bool(true),
            Some(php_array!["severity" => "warning", "anotherField2" => "aValue"]),
        ),
        (Value::Array(PhpArray::new()), None),
    ];
    for (fields, expected) in cases {
        let constraint: ConstraintRef = Arc::new(NotNull::new(
            None,
            Common {
                groups: None,
                payload: Value::Array(
                    php_array!["severity" => "warning", "anotherField2" => "aValue"],
                ),
            },
        ));
        let list = list(vec![violation(
            "a",
            "b",
            PhpArray::new(),
            Value::from("c"),
            "d",
            None,
            Some(constraint),
        )]);

        let mut context = PhpArray::new();
        context.insert(PAYLOAD_FIELDS, fields.clone());
        let normalized = ConstraintViolationListNormalizer::default()
            .normalize(&list, None, &context)
            .unwrap();
        let violation = normalized
            .as_array()
            .and_then(|n| n.get(&"violations".into()))
            .and_then(Value::as_array)
            .and_then(|v| v.get(&0.into()))
            .and_then(Value::as_array)
            .cloned()
            .unwrap();
        let payload = violation.get(&"payload".into());
        match expected {
            None => assert!(payload.is_none(), "{fields:?}"),
            Some(expected) => assert_eq!(Some(&Value::Array(expected)), payload, "{fields:?}"),
        }
    }
}

/// `assertEquals()` on arrays: keys in any order.
fn assert_equals(expected: &Value, actual: &Value) {
    assert!(
        php2rs_compatibility_tools::value::compare::loose_equals(expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}

#[test]
fn testNormalizeWithMetadataAwareNameConverterAndIndexedPath() {
    let normalizer = ConstraintViolationListNormalizer::new(
        PhpArray::new(),
        Some(metadata_aware_name_converter(&[
            DUMMY_CLASS_TWO,
            DUMMY_CLASS_ONE,
        ])),
    );
    let of = |message: &str, class: &str, path: &str| {
        violation(
            message,
            "a",
            PhpArray::new(),
            new_dummy_class(class),
            path,
            None,
            None,
        )
    };
    let list = list(vec![
        of("too long", DUMMY_CLASS_ONE, "code[0]"),
        of("too short", DUMMY_CLASS_TWO, "child[fooBar][0]"),
    ]);

    let normalized = normalize(&normalizer, &list);

    let paths: Vec<&Value> = normalized
        .as_array()
        .and_then(|data| data.get(&"violations".into()))
        .and_then(Value::as_array)
        .unwrap()
        .values()
        .map(|violation| {
            violation
                .as_array()
                .and_then(|violation| violation.get(&"propertyPath".into()))
                .unwrap()
        })
        .collect();
    assert_eq!(
        vec![
            &Value::from("identifier[0]"),
            &Value::from("nested[fooBar][0]")
        ],
        paths
    );
}
