//! `quoted_printable_encode()` against PHP 8.4's answers
//! (`tests/data/quoted_printable_encode.json`, recorded with
//! `scripts/record.sh mime-quoted-printable`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_mime::php::quoted_printable_encode;

#[test]
fn quoted_printable_encode_matches_php() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../data/quoted_printable_encode.json")).unwrap();
    assert!(cases.len() > 200);
    for case in cases {
        let input = base64::decode(case["input"].as_str().unwrap().as_bytes());
        let output = base64::decode(case["output"].as_str().unwrap().as_bytes());
        assert_eq!(
            String::from_utf8_lossy(&output),
            String::from_utf8_lossy(&quoted_printable_encode(&input)),
            "input {:?}",
            String::from_utf8_lossy(&input)
        );
    }
}
