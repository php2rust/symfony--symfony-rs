//! `php_strip_whitespace()` against PHP's answers, recorded with
//! `scripts/record.sh validator-strip-whitespace`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::vectors::base64;
use php2rs_rustfony_validator::php::strip_whitespace::php_strip_whitespace;
use serde_json::Value as Json;

#[test]
fn strip_whitespace_as_php() {
    let json: Json = serde_json::from_str(include_str!("../data/strip_whitespace.json")).unwrap();
    let cases = json["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 11);
    for case in cases {
        let source = base64(case["source"].as_str().unwrap()).unwrap();
        let stripped = base64(case["stripped"].as_str().unwrap()).unwrap();
        assert_eq!(
            String::from_utf8_lossy(&php_strip_whitespace(&source)),
            String::from_utf8_lossy(&stripped)
        );
    }
}
