//! `EmojiTransliterator` against ext-intl on ICU 72.1 (tests/data/oracle.json,
//! `scripts/record.sh emoji`).
//!
//! Upstream: none

use std::sync::LazyLock;

use php2rs_rustfony_emoji::{EmojiTransliterator, TransliterateError};
use serde_json::Value;

static ORACLE: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/oracle.json")).expect("tests/data/oracle.json")
});

fn cases(key: &str) -> &'static [Value] {
    ORACLE[key].as_array().expect("case list")
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn hex(s: &Value) -> Vec<u8> {
    let s = s.as_str().expect("hex string");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex digit"))
        .collect()
}

/// What PHP answered, in the oracle's shape.
fn answer(result: &Result<Vec<u8>, TransliterateError>) -> Value {
    match result {
        Ok(bytes) => {
            let hex: String = bytes
                .iter()
                .flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]])
                .map(char::from)
                .collect();
            serde_json::json!({ "result": hex })
        }
        Err(TransliterateError::Value(message)) => serde_json::json!({ "value_error": message }),
        Err(TransliterateError::Intl(error)) => {
            serde_json::json!({ "result": false, "code": error.code, "message": error.error_message() })
        }
    }
}

fn expected(case: &Value) -> Value {
    let mut case = case.as_object().expect("case").clone();
    for key in ["id", "direction", "input", "start", "end", "hangs"] {
        case.remove(key);
    }
    Value::Object(case)
}

#[test]
fn list_ids_match_php() {
    let ids: Vec<Value> = EmojiTransliterator::list_ids()
        .into_iter()
        .map(Value::String)
        .collect();
    assert_eq!(cases("list_ids"), ids.as_slice());
}

#[test]
fn create_matches_php() {
    for case in cases("create") {
        let id = case["id"].as_str().expect("id");
        let direction = case["direction"].as_i64().expect("direction");
        let got = match EmojiTransliterator::create(id, direction) {
            Ok(tr) => serde_json::json!({ "result": tr.id() }),
            Err(e) => serde_json::json!({ "exception": e.message, "code": e.code }),
        };
        assert_eq!(expected(case), got, "create({id:?}, {direction})");
    }
}

#[test]
fn whole_strings_match_php() {
    for case in cases("whole") {
        let id = case["id"].as_str().expect("id");
        let tr = EmojiTransliterator::create(id, EmojiTransliterator::FORWARD).expect("id");
        let got = answer(&tr.transliterate(&hex(&case["input"]), 0, -1));
        assert_eq!(expected(case), got, "{id} {}", case["input"]);
    }
}

/// The slices ICU 72 never returns from (`"hangs"`) give the port's
/// `Error converting value to UTF-8` error.
#[test]
fn slices_match_php() {
    let tr =
        EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).expect("emoji-en");
    for case in cases("slice") {
        let start = case["start"].as_i64().expect("start");
        let end = case["end"].as_i64().expect("end");
        let got = answer(&tr.transliterate(&hex(&case["input"]), start, end));
        let want = if case["hangs"] == Value::Bool(true) {
            serde_json::json!({ "result": false, "code": 10, "message": "Error converting value to UTF-8: U_INVALID_CHAR_FOUND" })
        } else {
            expected(case)
        };
        assert_eq!(want, got, "{} {start} {end}", case["input"]);
    }
}

#[test]
fn exceptions_match_php() {
    let tr =
        EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).expect("emoji-en");
    for case in cases("exceptions") {
        let start = case["start"].as_i64().expect("start");
        let end = case["end"].as_i64().expect("end");
        let got = match tr.transliterate(&hex(&case["input"]), start, end) {
            Err(TransliterateError::Intl(error)) => {
                let e = error.exception();
                serde_json::json!({ "exception": e.message, "code": e.code })
            }
            other => answer(&other),
        };
        assert_eq!(expected(case), got, "{} {start} {end}", case["input"]);
    }
}

#[test]
fn error_state_matches_php() {
    let state =
        |tr: &EmojiTransliterator| serde_json::json!([tr.get_error_code(), tr.get_error_message()]);
    let want: Vec<Value> = cases("error_state")
        .iter()
        .map(|c| serde_json::json!([c["code"], c["message"]]))
        .collect();
    let mut got = Vec::new();
    let tr =
        EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).expect("emoji-en");
    got.push(state(&tr));
    let _ = tr.transliterate(b"Abc", 1, 5);
    got.push(state(&tr));
    let _ = tr.transliterate(b"Abc", 1, 2);
    got.push(state(&tr));
    let _ = tr.transliterate(b"Not \xE9 UTF-8", 0, -1);
    got.push(state(&tr));
    let _ = tr.transliterate("😀😀".as_bytes(), 1, -1);
    got.push(state(&tr));
    let _ = tr.transliterate("😀".as_bytes(), 0, -1);
    got.push(state(&tr));
    let tr =
        EmojiTransliterator::create("emoji-en", EmojiTransliterator::FORWARD).expect("emoji-en");
    let _ = tr.transliterate(b"Not \xE9 UTF-8", 0, -1);
    got.push(state(&tr));
    assert_eq!(want, got);
}
