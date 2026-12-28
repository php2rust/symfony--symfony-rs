//! `strip_tags()` (which `DefaultHtmlToTextConverter` calls) against PHP
//! 8.4's answers (`tests/data/strip_tags.json`, recorded with
//! `scripts/record.sh mime-strip-tags`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_mime::php::strip_tags;

#[test]
fn strip_tags_matches_php() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../data/strip_tags.json")).unwrap();
    assert!(cases.len() > 4900);
    for case in cases {
        let input = base64::decode(case["input"].as_str().unwrap().as_bytes());
        let output = base64::decode(case["output"].as_str().unwrap().as_bytes());
        assert_eq!(
            String::from_utf8_lossy(&output),
            String::from_utf8_lossy(&strip_tags(&input)),
            "input {:?}",
            String::from_utf8_lossy(&input)
        );
    }
}
