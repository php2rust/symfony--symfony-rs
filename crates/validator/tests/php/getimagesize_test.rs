//! `getimagesize()` against PHP's answers, recorded with
//! `scripts/record.sh validator-getimagesize`.
//!
//! Upstream: none

use php2rs_rustfony_validator::php::getimagesize::getimagesize;
use serde_json::Value as Json;

/// The recorded cases: input bytes and PHP's width, height and type, or
/// `None` for `false`.
#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn cases() -> Vec<(Vec<u8>, Option<[i64; 3]>)> {
    let json: Json =
        serde_json::from_str(include_str!("../data/getimagesize.json")).expect("valid JSON");
    json.as_array()
        .expect("a list of cases")
        .iter()
        .map(|case| {
            let hex = case["input"].as_str().expect("hex input");
            let input = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex byte"))
                .collect();
            let size = case["size"]
                .as_array()
                .map(|size| [0, 1, 2].map(|i| size[i].as_i64().expect("an int")));
            (input, size)
        })
        .collect()
}

/// The types this port reads (`IMAGETYPE_GIF`, `_JPEG`, `_PNG`, `_BMP`,
/// `_WEBP`); PHP's other answers are refused.
const PORTED_TYPES: [i64; 5] = [1, 2, 3, 6, 18];

#[test]
fn getimagesize_as_php() {
    for (input, expected) in cases() {
        let actual = getimagesize(input.as_slice());
        match expected {
            Some(size) if !PORTED_TYPES.contains(&size[2]) => {
                assert!(actual.is_err(), "{input:?}: {actual:?}");
            }
            _ => {
                let actual = actual
                    .unwrap_or_else(|error| panic!("{input:?}: {error:?}"))
                    .map(|size| [size.width, size.height, size.image_type.value()]);
                assert_eq!(actual, expected, "{input:?}");
            }
        }
    }
}
