//! ProblemNormalizerContextBuilderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Context/Normalizer/ProblemNormalizerContextBuilderTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_serializer::context::ContextBuilderInterface;
use php2rs_rustfony_serializer::context::normalizer::ProblemNormalizerContextBuilder;
use php2rs_rustfony_serializer::normalizer::problem_normalizer::{STATUS, TITLE, TYPE};
use rstest::rstest;

/// `withersDataProvider()`.
#[rstest]
#[case::with_values(Some("title"), Some("type"), Some(418))]
#[case::with_null_values(None, None, None)]
fn testWithers(#[case] title: Option<&str>, #[case] ty: Option<&str>, #[case] status: Option<i64>) {
    let context = ProblemNormalizerContextBuilder::new()
        .with_title(title)
        .with_type(ty)
        .with_status_code(status.map(Value::Int))
        .to_array();
    assert_eq!(
        php_array![
            TITLE => title.map_or(Value::Null, Value::from),
            TYPE => ty.map_or(Value::Null, Value::from),
            STATUS => status.map_or(Value::Null, Value::Int),
        ],
        context
    );
}
