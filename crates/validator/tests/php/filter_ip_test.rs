//! `validate_ip()` against `filter_var()`'s answers, recorded with
//! `scripts/record.sh validator-filter-ip`.
//!
//! Upstream: none

use php2rs_rustfony_validator::php::filter_ip::validate_ip;
use serde_json::Value as Json;

/// The recorded cases: address, flags and whether `filter_var()` passed.
#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn cases() -> Vec<(String, i64, bool)> {
    let json: Json =
        serde_json::from_str(include_str!("../data/filter_ip.json")).expect("valid JSON");
    json["cases"]
        .as_array()
        .expect("a list of cases")
        .iter()
        .map(|case| {
            (
                case["ip"].as_str().expect("an address").to_owned(),
                case["flags"].as_i64().expect("flags"),
                case["valid"].as_bool().expect("bool"),
            )
        })
        .collect()
}

#[test]
fn validate_ip_as_php() {
    for (ip, flags, valid) in cases() {
        assert_eq!(validate_ip(ip.as_bytes(), flags), valid, "{ip:?} {flags}");
    }
}
