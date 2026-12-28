//! `validate_domain()` against `filter_var()`'s answers, recorded with
//! `scripts/record.sh validator-filter-domain`.
//!
//! Upstream: none

use php2rs_rustfony_validator::php::filter_domain::validate_domain;
use serde_json::Value as Json;

/// The recorded cases: input bytes, `FILTER_VALIDATE_DOMAIN` and the same
/// with `FILTER_FLAG_HOSTNAME`.
#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn cases() -> Vec<(Vec<u8>, bool, bool)> {
    let json: Json =
        serde_json::from_str(include_str!("../data/filter_domain.json")).expect("valid JSON");
    json.as_array()
        .expect("a list of cases")
        .iter()
        .map(|case| {
            let hex = case["input"].as_str().expect("hex input");
            let input = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex byte"))
                .collect();
            (
                input,
                case["domain"].as_bool().expect("bool"),
                case["hostname"].as_bool().expect("bool"),
            )
        })
        .collect()
}

#[test]
fn validate_domain_as_php() {
    for (input, domain, hostname) in cases() {
        assert_eq!(validate_domain(&input, false), domain, "{input:?}");
        assert_eq!(
            validate_domain(&input, true),
            hostname,
            "{input:?} (hostname)"
        );
    }
}
