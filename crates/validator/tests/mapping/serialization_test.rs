//! `mapping::serialization` against `serialize()` strings recorded from PHP
//! (`scripts/record.sh validator-serialize`): the metadata of every fixture
//! class with attributes, as `AttributeLoader` builds it, is written as PHP
//! writes it and read back equal.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::vectors::base64;
use php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata;
use php2rs_rustfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};
use php2rs_rustfony_validator::mapping::serialization::{
    serialize_class_metadata, unserialize_class_metadata,
};
use serde_json::Value as Json;

use crate::class_def::declare_fixtures;

#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn recording() -> Json {
    serde_json::from_str(include_str!("../data/serialize.json")).expect("valid JSON")
}

/// `serialize()`'s output for the recorder's case `name`.
#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
pub fn recorded(name: &str) -> Vec<u8> {
    let recording = recording();
    let serialized = recording["cases"][name]["serialized"]
        .as_str()
        .expect("a recorded case");
    base64(serialized).expect("base64")
}

#[test]
fn attribute_metadata_as_php() {
    declare_fixtures();
    let recording = recording();
    let classes = recording["attributes"].as_object().expect("classes");
    let (mut compared, mut errors) = (0, 0);
    let mut failures = Vec::new();
    for (class, case) in classes {
        let mut metadata = ClassMetadata::new(class);
        if let Err(e) = AttributeLoader::default().load_class_metadata(&mut metadata) {
            failures.push(format!("{class}: load: {e}"));
            continue;
        }
        let got = serialize_class_metadata(&metadata);
        if let Some(error) = case.get("error") {
            let message = error[1].as_str().expect("a message");
            if message.starts_with("Serialization of 'Closure'") {
                match got {
                    Err(e) if e.to_string() == format!("Exception: {message}") => errors += 1,
                    other => failures.push(format!("{class}: expected {message}, got {other:?}")),
                }
            } else {
                // PHP could not build the metadata (the Cron constraint
                // needs cron-expression, which the oracle lacks)
                errors += 1;
            }
            continue;
        }
        let expected = base64(case["serialized"].as_str().expect("base64")).expect("base64");
        match got {
            Ok(bytes) if bytes.as_bytes() == expected => {}
            Ok(bytes) => {
                failures.push(format!(
                    "{class}:\n  php:  {}\n  rust: {}",
                    String::from_utf8_lossy(&expected),
                    bytes.to_string_lossy()
                ));
                continue;
            }
            Err(e) => {
                failures.push(format!("{class}: {e}"));
                continue;
            }
        }
        match unserialize_class_metadata(&expected) {
            Ok(read) if read == metadata => compared += 1,
            Ok(read) => failures.push(format!("{class}: read back {read:?}")),
            Err(e) => failures.push(format!("{class}: unserialize: {e}")),
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_eq!((compared, errors), (172, 2));
}
