//! `AbstractHeader::PHRASE_REGEX` (matched by hand: php-pcre has no
//! `(?1)` recursion) against PHP 8.4's `preg_match()` answers
//! (`tests/data/phrase.json`, recorded with `scripts/record.sh
//! mime-phrase`). Where PHP's `preg_match()` fails (backtrack limit),
//! `createPhrase()` reads it as "not a phrase"; the port answers `false`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::base64;
use php2rs_rustfony_mime::header::is_phrase;

#[test]
fn phrase_pattern_matches_php() {
    let cases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../data/phrase.json")).unwrap();
    assert!(cases.len() > 900);
    for case in cases {
        let input = base64::decode(case["input"].as_str().unwrap().as_bytes());
        assert_eq!(
            case["match"].as_bool().unwrap(),
            is_phrase(&input),
            "input {:?}",
            String::from_utf8_lossy(&input)
        );
    }
}
