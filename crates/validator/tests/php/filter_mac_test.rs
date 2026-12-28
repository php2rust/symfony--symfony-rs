//! `validate_mac()` against `filter_var()`'s answers, recorded with
//! `scripts/record.sh validator-filter-mac`.
//!
//! Upstream: none

use php2rs_rustfony_validator::php::filter_mac::validate_mac;
use serde_json::Value as Json;

/// The recorded cases: input bytes and the `FILTER_VALIDATE_MAC` answer.
#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn cases() -> Vec<(Vec<u8>, bool)> {
    let json: Json =
        serde_json::from_str(include_str!("../data/filter_mac.json")).expect("valid JSON");
    json.as_array()
        .expect("a list of cases")
        .iter()
        .map(|case| {
            let hex = case["input"].as_str().expect("hex input");
            let input = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex byte"))
                .collect();
            (input, case["valid"].as_bool().expect("bool"))
        })
        .collect()
}

#[test]
fn validate_mac_as_php() {
    for (input, valid) in cases() {
        assert_eq!(validate_mac(&input), valid, "{input:?}");
    }
}
