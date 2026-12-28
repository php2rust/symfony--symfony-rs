//! `internal::filter_ip::validate_ip()` against PHP's
//! `filter_var($ip, FILTER_VALIDATE_IP, $flags)`, recorded by
//! `scripts/record.sh http-client-filter-ip`.
//!
//! Upstream: none

use php2rs_rustfony_http_client::internal::filter_ip::validate_ip;
use serde_json::Value as Json;

#[test]
fn validate_ip_as_php() {
    let data: Json =
        serde_json::from_str(include_str!("data/filter_ip.json")).expect("the recording parses");
    let cases = data["cases"].as_array().expect("cases");
    assert_ne!(0, cases.len());
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|case| {
            let ip = case["ip"].as_str().expect("ip");
            let flags = case["flags"].as_i64().expect("flags");
            let valid = case["valid"].as_bool().expect("valid");
            (valid != validate_ip(ip.as_bytes(), flags))
                .then(|| format!("{ip} flags={flags}: PHP {valid}"))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}
