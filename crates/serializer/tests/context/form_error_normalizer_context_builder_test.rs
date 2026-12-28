//! FormErrorNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/FormErrorNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::FormErrorNormalizerContextBuilder;
use php2rs_rustfony_serializer::normalizer::form_error_normalizer::{CODE, TITLE, TYPE};
use rstest::rstest;

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(Some("title"), Some("type"), Some(418))]
#[case::with_null_values(None, None, None)]
fn testWithers(#[case] title: Option<&str>, #[case] ty: Option<&str>, #[case] code: Option<i64>) {
    let context = FormErrorNormalizerContextBuilder::new()
        .with_title(title)
        .with_type(ty)
        .with_status_code(code)
        .to_array();
    assert_eq!(
        php_array![
            TITLE => title.map_or(Value::Null, Value::from),
            TYPE => ty.map_or(Value::Null, Value::from),
            CODE => code.map_or(Value::Null, Value::Int),
        ],
        context
    );
}
