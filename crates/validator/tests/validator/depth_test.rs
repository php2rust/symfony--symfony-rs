//! The validator with deeply nested objects, against PHP
//! (`data/depth.json`, `oracle/recorders/validator_depth.php`). PHP keeps
//! the frames of its functions on the heap, so the validator follows
//! `Valid` through a chain of objects as long as the 511 objects that the
//! Serializer reads from JSON, and through 3,000 arrays that the
//! application made, one in the other. The port does the same on the stack
//! of a request's thread (2 MiB). `reference` has `Valid` and `NotNull`, so
//! the one violation is at the end of the chain.
//!
//! Upstream: none

use std::thread;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use serde_json::Value as Json;

use super::recursive_validator_test::{new_entity, set, set_up, valid};
use crate::common::shared;

/// The stack of a thread that Rust starts with no size given.
const THREAD_STACK: usize = 2 * 1024 * 1024;

#[expect(
    clippy::expect_used,
    reason = "a recording that is not JSON fails the test"
)]
fn data() -> Json {
    serde_json::from_str(include_str!("../data/depth.json")).expect("the recording is JSON")
}

/// The recorder's entities: `levels` + 1 in a chain (`objects`), or two
/// with `levels` arrays between them (`arrays`). The chain is made from its
/// end.
fn graph(shape: &str, levels: u64) -> Value {
    let mut value = new_entity();
    if shape == "objects" {
        for _ in 0..levels {
            let owner = new_entity();
            set(&owner, "reference", value);
            value = owner;
        }
        value
    } else {
        for _ in 0..levels {
            value = Value::Array(PhpArray::list([value]));
        }
        let root = new_entity();
        set(&root, "reference", value);
        root
    }
}

/// The recorder's `violations` of one case.
#[expect(
    clippy::expect_used,
    reason = "a constraint that the metadata refuses, or a validation that fails, fails the test"
)]
fn violations(shape: &str, levels: u64) -> Json {
    let test = set_up();
    for constraint in [valid(), shared(NotNull::new(None, Common::default()))] {
        test.metadata()
            .add_property_constraint("reference", constraint)
            .expect("the metadata takes the constraint");
    }
    let list = test
        .validate(&graph(shape, levels), None, None)
        .expect("the validator gives a list");
    list.iter()
        .map(|violation| {
            serde_json::json!({
                "message": violation.get_message().to_php_string().to_string_lossy(),
                "path": violation.get_property_path(),
            })
        })
        .collect()
}

#[test]
fn deeply_nested_objects_give_the_violations_of_php() {
    let data = data();
    let failures = thread::Builder::new()
        .stack_size(THREAD_STACK)
        .spawn(move || {
            let mut failures = Vec::new();
            for case in data["cases"].as_array().unwrap() {
                let shape = case["shape"].as_str().unwrap();
                let levels = case["levels"].as_u64().unwrap();
                let violations = violations(shape, levels);
                if violations != case["violations"] {
                    failures.push(format!(
                        "{shape} with {levels} levels:\n  port: {violations}\n  PHP:  {}",
                        case["violations"]
                    ));
                }
            }
            failures
        })
        .unwrap()
        .join()
        .unwrap();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_recording_goes_as_deep_as_json_decode_and_deeper_in_arrays() {
    let data = data();
    assert_eq!(data["php"], "8.4.27");
    let deepest = |shape: &str| {
        data["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|case| case["shape"] == shape)
            .map(|case| case["levels"].as_u64().unwrap())
            .max()
    };
    assert_eq!(
        (deepest("objects"), deepest("arrays")),
        (Some(510), Some(3000))
    );
}
