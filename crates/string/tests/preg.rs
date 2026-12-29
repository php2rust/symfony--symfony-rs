//! The `preg_*()` functions as symfony/string calls them, against the
//! answers recorded from PHP 8.4.27 (tests/data/preg.json,
//! `oracle/recorders/string_preg.php`, `scripts/record.sh string`): named
//! groups, groups that take no part in the match, and patterns that match an
//! empty string.
//!
//! Upstream: none
#![allow(
    clippy::expect_used,
    reason = "a test helper fails the test on bad test data"
)]

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_rustfony_string::preg::{Regex, UNMATCHED_AS_NULL, matches};
use serde_json::Value as Json;

fn text(value: &Json) -> &[u8] {
    value.as_str().expect("a string").as_bytes()
}

fn int(value: &Json) -> i64 {
    value.as_i64().expect("an integer")
}

/// Each result that is not PHP's.
fn differences(case: &Json) -> Vec<String> {
    let subject = text(&case["subject"]);
    let regex = Regex::new(text(&case["pattern"]), "preg_match").expect("a pattern");
    let mut differences = Vec::new();
    let mut check = |what: &str, step: &Json, php: String, rust: String| {
        if php != rust {
            let (pattern, subject) = (&case["pattern"], &case["subject"]);
            differences.push(format!(
                "{what} {pattern} {subject} {step}\n  PHP  {php}\n  Rust {rust}"
            ));
        }
    };
    for step in case["match"].as_array().expect("the matches") {
        let flags = int(&step["flags"]) | UNMATCHED_AS_NULL;
        let rust = match matches(&regex, subject, flags, int(&step["offset"])) {
            Ok(found) => String::from_utf8_lossy(serialize(&found).as_bytes()).into_owned(),
            Err(e) => e.to_string().replace("Matching failed with error: ", ""),
        };
        check(
            "match",
            &step["flags"],
            step["matches"].as_str().expect("a string").to_owned(),
            rust,
        );
    }
    for step in case["replace"].as_array().expect("the replacements") {
        let rust = regex
            .replace(subject, text(&step["to"]), None)
            .expect("a string");
        check(
            "replace",
            &step["to"],
            step["result"].as_str().expect("a string").to_owned(),
            String::from_utf8_lossy(&rust).into_owned(),
        );
    }
    for step in case["split"].as_array().expect("the pieces") {
        let pieces: Vec<Json> = regex
            .split(subject, int(&step["limit"]), int(&step["flags"]))
            .expect("the pieces")
            .into_iter()
            .map(|(piece, at)| serde_json::json!([String::from_utf8_lossy(&piece), at]))
            .collect();
        check(
            "split",
            &serde_json::json!([step["flags"], step["limit"]]),
            step["pieces"].to_string(),
            Json::Array(pieces).to_string(),
        );
    }
    differences
}

#[test]
fn preg_functions_answer_as_php() {
    let cases: Vec<Json> = serde_json::from_str(include_str!("data/preg.json")).expect("JSON");
    let differences: Vec<String> = cases.iter().flat_map(differences).collect();
    assert!(
        differences.is_empty(),
        "{} differ:\n{}",
        differences.len(),
        differences[..].join("\n")
    );
}
