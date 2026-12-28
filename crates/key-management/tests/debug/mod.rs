//! The tests of the decorators for the profiler.
//!
//! Upstream: none

mod traceable_data_key_store_test;
mod traceable_envelope_encrypter_test;
mod traceable_kms_test;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_rustfony_key_management::data_collector::KeyManagementDataCollector;

/// `assertStringNotContainsString($text, serialize($collector))`.
#[track_caller]
fn assert_not_collected(collector: &KeyManagementDataCollector, text: &[u8]) {
    let collected = serialize(&Value::from(collector.serialize()));
    let mut parts = collected.as_bytes().windows(text.len());
    assert!(!parts.any(|part| part == text));
}
