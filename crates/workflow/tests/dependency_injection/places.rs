//! Port of Tests/Fixtures/Places.php.
//!
//! Upstream: symfony/workflow Tests/Fixtures/Places.php

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::{ClassKind, ClassMetadata};

use super::workflow_files::PLACES;

/// `$class::cases()` of a string-backed enum.
pub fn string_cases(class: &str, cases: &[(&str, &str)]) -> Vec<EnumCase> {
    let cases: Vec<_> = cases
        .iter()
        .map(|(name, value)| ((*name).to_owned(), Some(Value::from(*value))))
        .collect();
    EnumCase::declare(class, &cases)
}

/// The class `class`, an enum of these cases.
pub fn enum_metadata(class: &str, cases: Vec<EnumCase>) -> ClassMetadata {
    let mut metadata = ClassMetadata::class(class);
    metadata.kind = ClassKind::Enum;
    for case in cases {
        let name = case.name().to_owned();
        metadata = metadata.with_constant(&name, Value::Object(case.object()));
    }
    metadata
}

fn places() -> Vec<EnumCase> {
    string_cases(PLACES, &[("A", "a"), ("B", "b"), ("C", "c")])
}

/// `Places::cases()`.
pub fn cases() -> PhpArray {
    PhpArray::list(
        places()
            .into_iter()
            .map(|case| Value::Object(case.object())),
    )
}

/// `Places::$name`.
pub fn case(name: &str) -> Value {
    places()
        .into_iter()
        .find(|case| case.name() == name)
        .map(|case| Value::Object(case.object()))
        .unwrap()
}

/// `enum Places: string`.
pub fn metadata() -> ClassMetadata {
    enum_metadata(PLACES, places())
}
