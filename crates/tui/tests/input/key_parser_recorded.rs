//! `KeyParser` against what PHP 8.4.27 made of the same input
//! (`tests/data/key_parser.json`, `oracle/recorders/tui_key_parser.php`):
//! every byte and ESC + byte, CSI u and modifyOtherKeys sequences over many
//! code points and modifiers, empty and missing fields, the function key
//! forms and a final "\n", with the Kitty protocol off and on.
//!
//! Upstream: none

use php2rs_rustfony_tui::input::{KeyEventType, KeyParser};
use serde_json::Value;

use crate::support::{recorded, show};

const VECTORS: &str = include_str!("../data/key_parser.json");

fn event_type(value: &Value) -> KeyEventType {
    match value.as_i64() {
        Some(1) => KeyEventType::Press,
        Some(2) => KeyEventType::Repeat,
        Some(3) => KeyEventType::Release,
        other => panic!("an event type, not {other:?}"),
    }
}

#[test]
fn recordedInputs() {
    let vectors: Value = serde_json::from_str(VECTORS).expect("JSON");
    let key_ids: Vec<&str> = vectors["key_ids"]
        .as_array()
        .expect("key ids")
        .iter()
        .map(|id| id.as_str().expect("a key id"))
        .collect();
    let cases = vectors["cases"].as_array().expect("cases");
    assert_eq!(cases.len(), 6650);

    let parser = KeyParser::new();
    let mut failures = Vec::new();
    for case in cases {
        let input = recorded(&case["input"]);
        let kitty = case["kitty"].as_bool().expect("a flag");
        parser.set_kitty_protocol_active(kitty);
        let what = format!("{} (kitty {kitty})", show(&input).escape_debug());

        let expected = (!case["parse"].is_null()).then(|| {
            let parsed = &case["parse"];
            (
                recorded(&parsed[0]),
                parsed[1]
                    .as_array()
                    .expect("modifiers")
                    .iter()
                    .map(recorded)
                    .collect::<Vec<_>>(),
                event_type(&parsed[2]),
            )
        });
        let actual = parser
            .parse(&input)
            .map(|parsed| (parsed.key, parsed.modifiers, parsed.event_type));
        if actual != expected {
            failures.push(format!("parse {what}: {actual:?} != {expected:?}"));
        }

        let printable = parser.decode_printable(&input);
        if printable.as_deref() != case["printable"].as_str() {
            failures.push(format!(
                "decodePrintable {what}: {printable:?} != {}",
                case["printable"]
            ));
        }
        if parser.is_key_release(&input) != case["release"].as_bool().expect("a flag") {
            failures.push(format!("isKeyRelease {what}"));
        }
        if parser.is_key_repeat(&input) != case["repeat"].as_bool().expect("a flag") {
            failures.push(format!("isKeyRepeat {what}"));
        }

        let expected_matches: Vec<&str> = case["matches"]
            .as_array()
            .expect("matches")
            .iter()
            .map(|id| id.as_str().expect("a key id"))
            .collect();
        let matches: Vec<&str> = key_ids
            .iter()
            .copied()
            .filter(|key_id| parser.matches(&input, key_id))
            .collect();
        if matches != expected_matches {
            failures.push(format!(
                "matches {what}: {matches:?} != {expected_matches:?}"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
