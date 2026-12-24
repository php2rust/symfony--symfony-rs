//! The integration tests, built as one binary. They replay
//! `data/attributes.json` (`oracle/recorders/service_contracts_attributes.php`,
//! `scripts/record.sh service-contracts-attributes`): the objects that
//! `Required` and `SubscribedService` build from their arguments.
//!
//! Upstream: none

#![allow(clippy::unwrap_used, reason = "test code: a panic is a test failure")]

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_service_contracts::attribute::{Required, SubscribedService};
use rstest::{fixture, rstest};
use serde_json::Value as Json;

/// A recorded case: its arguments and `serialize()` of the object PHP
/// built.
struct Case {
    arguments: PhpArray,
    instance: String,
}

/// The recorded cases.
#[fixture]
#[once]
fn recorded() -> Vec<Json> {
    serde_json::from_str(include_str!("data/attributes.json")).unwrap()
}

fn case(recorded: &[Json], name: &str) -> Case {
    let case = recorded.iter().find(|c| c["name"] == name).unwrap();
    let mut classes = Classes::new();
    classes.allow("stdClass");
    let Some(Value::Array(arguments)) = unserialize(
        case["arguments"].as_str().unwrap().as_bytes(),
        &classes,
        &Registry::default(),
    ) else {
        panic!("the arguments of {name} are an array");
    };
    Case {
        arguments,
        instance: case["instance"].as_str().unwrap().to_string(),
    }
}

#[rstest]
#[case::required_default("required_default")]
#[case::required_priority("required_priority")]
#[case::required_named("required_named")]
fn required_builds_the_object_php_builds(recorded: &[Json], #[case] name: &str) {
    let case = case(recorded, name);
    let priority = case
        .arguments
        .get(&Key::Int(0))
        .or_else(|| case.arguments.get(&Key::from("priority")))
        .map_or(0, |v| match v {
            Value::Int(i) => *i,
            _ => 0,
        });
    assert_eq!(
        serialize(&Required::new(priority).to_value()).to_string_lossy(),
        case.instance
    );
}

#[rstest]
#[case::subscribed_service_default("subscribed_service_default")]
#[case::subscribed_service_key_type("subscribed_service_key_type")]
#[case::subscribed_service_nullable("subscribed_service_nullable")]
#[case::subscribed_service_one_attribute("subscribed_service_one_attribute")]
#[case::subscribed_service_attribute_list("subscribed_service_attribute_list")]
fn subscribed_service_builds_the_object_php_builds(recorded: &[Json], #[case] name: &str) {
    let case = case(recorded, name);
    assert_eq!(
        serialize(&SubscribedService::from_arguments(&case.arguments).to_value()).to_string_lossy(),
        case.instance
    );
}
