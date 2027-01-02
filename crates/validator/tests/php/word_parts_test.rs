//! `word_parts()` against `IntlBreakIterator::createWordInstance()`'s
//! parts, recorded with `scripts/record.sh validator-word-parts`
//! (ICU 78.3, default locale `en_US_POSIX`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::vectors::base64;
use php2rs_rustfony_validator::php::word_parts::{Part, word_parts};
use serde_json::Value as Json;

/// A recorded case: locale, text and PHP's parts.
struct Case {
    locale: Option<String>,
    text: Vec<u8>,
    parts: Vec<Part>,
}

#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn cases() -> Vec<Case> {
    let json: Json =
        serde_json::from_str(include_str!("../data/word_parts.json")).expect("valid JSON");
    json["cases"]
        .as_array()
        .expect("a list of cases")
        .iter()
        .map(|case| Case {
            locale: case["locale"].as_str().map(str::to_owned),
            text: base64(case["string"].as_str().expect("base64 text")).expect("base64"),
            parts: case["parts"]
                .as_array()
                .expect("a list of parts")
                .iter()
                .zip(case["words"].as_array().expect("a list of flags"))
                .map(|(part, is_word)| Part {
                    text: base64(part.as_str().expect("base64 part")).expect("base64"),
                    is_word: is_word.as_bool().expect("a flag"),
                })
                .collect(),
        })
        .collect()
}

/// The text whose hiragana ICU 78.3 breaks letter by letter (PLAN.md
/// decision 24).
const HIRAGANA: &str = "カタカナ ひらがな 漢字";

#[test]
fn word_parts_as_php() {
    let default_locale = php2rs_compatibility_tools::intl::Locale::get_default();
    // the oracle's default locale
    php2rs_compatibility_tools::intl::Locale::set_default("en_US_POSIX");

    let mut compared = 0;
    for case in cases() {
        let got = word_parts(&case.text, case.locale.as_deref());
        if case.locale.is_none() {
            // en_US_POSIX: its own word rules are refused
            assert!(
                got.as_ref().is_err_and(|e| e.class_name() == "Unsupported"),
                "{:?}",
                String::from_utf8_lossy(&case.text)
            );
            continue;
        }
        let Ok(got) = got else {
            panic!(
                "{:?} {:?}: {got:?}",
                case.locale,
                String::from_utf8_lossy(&case.text)
            );
        };
        if case.text == HIRAGANA.as_bytes() {
            assert_ne!(
                got, case.parts,
                "the known difference is gone: update decision 24"
            );
            continue;
        }
        let show = |parts: &[Part]| -> Vec<(String, bool)> {
            parts
                .iter()
                .map(|part| {
                    (
                        String::from_utf8_lossy(&part.text).into_owned(),
                        part.is_word,
                    )
                })
                .collect()
        };
        assert_eq!(show(&got), show(&case.parts), "{:?}", case.locale);
        assert_eq!(got, case.parts);
        compared += 1;
    }
    assert_eq!(compared, 432);

    php2rs_compatibility_tools::intl::Locale::set_default(&default_locale);
}

#[test]
fn word_parts_refuses_posix_locales() {
    for locale in ["en_US_POSIX", "en-us-posix", "C", "POSIX", "c.UTF-8"] {
        assert!(word_parts(b"a.b", Some(locale)).is_err(), "{locale}");
    }
}
