//! ConstraintViolationListNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/ConstraintViolationListNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::ConstraintViolationListNormalizerContextBuilder;
use php2rs_rustfony_serializer::normalizer::constraint_violation_list_normalizer::{
    INSTANCE, PAYLOAD_FIELDS, STATUS, TITLE, TYPE,
};
use rstest::rstest;

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(true)]
#[case::with_null_values(false)]
fn testWithers(#[case] with_values: bool) {
    let instance = if with_values {
        StdClass::object(PhpArray::new())
    } else {
        Value::Null
    };
    let values = if with_values {
        php_array![
            INSTANCE => instance.clone(),
            STATUS => 418,
            TITLE => "title",
            TYPE => "type",
            PAYLOAD_FIELDS => php_array!["field"],
        ]
    } else {
        php_array![
            INSTANCE => Value::Null,
            STATUS => Value::Null,
            TITLE => Value::Null,
            TYPE => Value::Null,
            PAYLOAD_FIELDS => Value::Null,
        ]
    };
    let context = ConstraintViolationListNormalizerContextBuilder::new()
        .with_instance(instance)
        .with_status(with_values.then_some(418))
        .with_title(with_values.then_some("title"))
        .with_type(with_values.then_some("type"))
        .with_payload_fields(with_values.then(|| php_array!["field"]))
        .to_array();
    assert_eq!(values, context);
}
