//! `mb_detect_encoding()` against PHP's answers, recorded with
//! `scripts/record.sh validator-mb-detect-encoding`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::vectors::base64;
use php2rs_rustfony_validator::php::mb_detect_encoding::{Encodings, mb_detect_encoding};
use serde_json::Value as Json;

#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn recording() -> Json {
    serde_json::from_str(include_str!("../data/mb_detect_encoding.json")).expect("valid JSON")
}

/// Whether PHP's answer is a choice by score between UTF-8 and ISO-8859-1,
/// which is refused (PLAN.md decision 25).
fn is_scored(string: &[u8], encodings: &Json) -> bool {
    let names: Vec<String> = match encodings {
        Json::String(list) => list
            .split(',')
            .map(|n| n.trim().to_ascii_uppercase())
            .collect(),
        Json::Array(names) => names
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_ascii_uppercase)
            .collect(),
        _ => vec![],
    };
    let utf8 = names.iter().any(|n| n == "UTF-8" || n == "UTF8");
    let latin1 = names.iter().any(|n| n == "ISO-8859-1" || n == "LATIN1");
    !string.is_ascii() && std::str::from_utf8(string).is_ok() && utf8 && latin1
}

#[test]
fn mb_detect_encoding_as_php() {
    let recording = recording();
    let cases = recording["cases"].as_array().expect("a list of cases");
    let (mut compared, mut refused) = (0, 0);
    for case in cases {
        let string = base64(case["string"].as_str().expect("base64")).expect("base64");
        let names: Vec<String>;
        let encodings = match &case["encodings"] {
            Json::Null => Encodings::DetectOrder,
            Json::String(list) => Encodings::List(list),
            Json::Array(list) => {
                names = list
                    .iter()
                    .map(|n| n.as_str().expect("a name").to_owned())
                    .collect();
                Encodings::Names(&names)
            }
            other => panic!("{other}"),
        };
        let got = mb_detect_encoding(&string, encodings);
        let context = format!(
            "{:?} {}",
            String::from_utf8_lossy(&string),
            case["encodings"]
        );
        if let Some(error) = case.get("error") {
            let got = got.expect_err(&context);
            assert_eq!(
                got.to_string(),
                format!(
                    "{}: {}",
                    error[0].as_str().expect("a class"),
                    error[1].as_str().expect("a message")
                ),
                "{context}"
            );
        } else if is_scored(&string, &case["encodings"]) {
            let error = got.expect_err(&context);
            assert_eq!(error.class_name(), "Unsupported", "{context}");
            refused += 1;
        } else {
            let expected = case["result"].as_str();
            assert_eq!(got.expect(&context), expected, "{context}");
            compared += 1;
        }
    }
    assert_eq!((compared, refused), (886, 44));
}
