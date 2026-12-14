//! The `Tests/Dumper` directory, and the assertions recorded from PHP
//! for it (`scripts/record.sh workflow-dumpers`).
//!
//! Upstream: none

mod graphviz_dumper_test;
mod mermaid_dumper_test;
mod plant_uml_dumper_test;
mod state_machine_graphviz_dumper_test;

use std::sync::LazyLock;

use serde_json::Value as Json;

/// `tests/data/dumpers.json`: per test (and data set), the assertions
/// upstream's test made, as `[kind, expected]`.
static RECORDED: LazyLock<serde_json::Map<String, Json>> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/dumpers.json")).unwrap());

/// The recorded assertions of `test`.
fn recorded(test: &str) -> &'static [Json] {
    match RECORDED.get(test) {
        Some(Json::Array(assertions)) if !assertions.is_empty() => assertions,
        _ => panic!("no recorded assertions for {test}"),
    }
}

/// Makes the recorded assertions of `test` on `dump`.
fn check(test: &str, dump: &str) {
    check_part(test, recorded(test), dump);
}

/// Makes `assertions` (`equals`, `contains` or `not_contains`) on
/// `dump`.
fn check_part(test: &str, assertions: &[Json], dump: &str) {
    for assertion in assertions {
        let expected = assertion[1].as_str().unwrap();
        match assertion[0].as_str().unwrap() {
            "equals" => assert_eq!(dump, expected, "{test}"),
            "contains" => assert!(
                dump.contains(expected),
                "{test}: {expected:?} not in\n{dump}"
            ),
            "not_contains" => assert!(!dump.contains(expected), "{test}: {expected:?} in\n{dump}"),
            other => panic!("unknown assertion {other}"),
        }
    }
}
