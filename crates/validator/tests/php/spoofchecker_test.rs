//! `Spoofchecker` against PHP's answers, recorded with
//! `scripts/record.sh validator-spoofchecker` (ICU 78.3, Unicode 17.0).
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::LazyLock;

use icu_properties::props::{CanonicalCombiningClass, GeneralCategory, Script};
use icu_properties::script::ScriptWithExtensions;
use icu_properties::{CodePointMapData, PropertyNamesShort};
use php2rs_compatibility_tools::value::vectors::base64;
use php2rs_rustfony_validator::php::spoofchecker::{self, Spoofchecker};
use serde_json::Value as Json;

#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
static RECORDED: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/spoofchecker.json")).expect("valid JSON")
});

#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn section(name: &str) -> &'static Vec<Json> {
    RECORDED[name].as_array().expect("a list")
}

#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn int(value: &Json) -> u32 {
    u32::try_from(value.as_u64().expect("an integer")).expect("a code point")
}

#[expect(clippy::expect_used, reason = "the recorded file is part of the test")]
fn text(value: &Json) -> Vec<u8> {
    base64(value.as_str().expect("base64 text")).expect("base64")
}

fn script_name(script: Script) -> &'static str {
    PropertyNamesShort::<Script>::new()
        .get(script)
        .unwrap_or("?")
}

/// Code points whose recorded answer differs, at most ten of them.
fn report(mismatches: &[String]) {
    assert!(
        mismatches.is_empty(),
        "{} mismatches, the first: {:#?}",
        mismatches.len(),
        &mismatches[..mismatches.len().min(10)]
    );
}

#[test]
fn script_property_as_icu() {
    let scripts = ScriptWithExtensions::new();
    let mut mismatches = Vec::new();
    for range in section("sc") {
        for code in int(&range[0])..=int(&range[1]) {
            let name = script_name(scripts.get_script_val32(code));
            if Some(name) != range[2].as_str() {
                mismatches.push(format!("U+{code:04X}: {name}, ICU {}", range[2]));
            }
        }
    }
    report(&mismatches);
}

/// The code points of a general category, as ranges.
fn ranges_of(category: GeneralCategory) -> Vec<(u32, u32)> {
    let categories = CodePointMapData::<GeneralCategory>::new();
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for code in 0..=0x10_ffff_u32 {
        if (0xd800..=0xdfff).contains(&code) || categories.get32(code) != category {
            continue;
        }
        match ranges.last_mut() {
            Some(last) if last.1 + 1 == code => last.1 = code,
            _ => ranges.push((code, code)),
        }
    }
    ranges
}

#[test]
fn nonspacing_marks_as_icu() {
    let recorded: Vec<(u32, u32)> = section("mn")
        .iter()
        .map(|range| (int(&range[0]), int(&range[1])))
        .collect();
    assert_eq!(ranges_of(GeneralCategory::NonspacingMark), recorded);
}

#[test]
fn decimal_digits_as_icu() {
    // each recorded run starts with a zero, so a digit's zero is the
    // start of its run of ten
    let recorded: Vec<(u32, u32)> = section("nd")
        .iter()
        .map(|run| {
            assert_eq!(run[2], 0, "run {run}");
            (int(&run[0]), int(&run[1]))
        })
        .collect();
    assert_eq!(ranges_of(GeneralCategory::DecimalNumber), recorded);
    assert!(
        recorded
            .iter()
            .all(|(first, last)| (last - first + 1) % 10 == 0)
    );
}

#[test]
fn hidden_overlay_leads_as_icu() {
    let mut checker = Spoofchecker::new();
    assert!(checker.set_checks(spoofchecker::HIDDEN_OVERLAY));
    let recorded: Vec<(u32, u32)> = section("lead")
        .iter()
        .map(|range| (int(&range[0]), int(&range[1])))
        .collect();
    let mut leads: Vec<(u32, u32)> = Vec::new();
    for ch in (0..=0x10_ffff_u32).filter_map(char::from_u32) {
        let text = format!("{ch}\u{0307}");
        // the recorder kept the characters of combining class 0 or 230
        // (U+0307's)
        let class = CodePointMapData::<CanonicalCombiningClass>::new().get(ch);
        if !(class == CanonicalCombiningClass::NotReordered
            || class == CanonicalCombiningClass::Above)
            || !checker.is_suspicious(text.as_bytes()).0
        {
            continue;
        }
        let code = u32::from(ch);
        match leads.last_mut() {
            Some(last) if last.1 + 1 == code => last.1 = code,
            _ => leads.push((code, code)),
        }
    }
    assert_eq!(leads, recorded);
}

#[test]
fn allowed_locales_as_icu() {
    // the first code point of each script, as the recorder took it
    let mut first: BTreeMap<String, u32> = BTreeMap::new();
    for range in section("sc") {
        first
            .entry(range[2].as_str().expect("a script").to_owned())
            .or_insert_with(|| int(&range[0]));
    }
    let mut mismatches = Vec::new();
    for (list, recorded) in RECORDED["locales"].as_object().expect("locale lists") {
        let mut checker = Spoofchecker::new();
        checker.set_allowed_locales(list);
        assert!(checker.set_checks(spoofchecker::CHAR_LIMIT));
        let allowed: Vec<&str> = first
            .iter()
            .filter(|(_, code)| {
                let ch = char::from_u32(**code).expect("a character");
                !checker.is_suspicious(ch.to_string().as_bytes()).0
            })
            .map(|(name, _)| name.as_str())
            .collect();
        let mut recorded: Vec<&str> = recorded
            .as_array()
            .expect("scripts")
            .iter()
            .map(|script| script.as_str().expect("a script"))
            .collect();
        recorded.sort_unstable();
        let same = if recorded == ["*"] {
            allowed.len() > 100
        } else {
            allowed == recorded
        };
        if !same {
            mismatches.push(format!("{list:?}: {allowed:?}, ICU {recorded:?}"));
        }
    }
    report(&mismatches);
}

#[test]
fn restriction_levels_as_icu() {
    let checker = Spoofchecker::new();
    let mut mismatches = Vec::new();
    for entry in section("levels") {
        let bytes = text(&entry[0]);
        let string = String::from_utf8(bytes).expect("UTF-8");
        let level = checker.restriction_level(&string);
        let index = spoofchecker::LEVELS.iter().position(|&l| l == level);
        let recorded = entry[1]
            .as_u64()
            .and_then(|index| usize::try_from(index).ok());
        if index != recorded {
            mismatches.push(format!("{string:?}: {index:?}, ICU {recorded:?}"));
        }
    }
    report(&mismatches);
}

#[test]
fn is_suspicious_as_php() {
    let mut mismatches = Vec::new();
    for case in section("cases") {
        let mut checker = Spoofchecker::new();
        if let Some(locales) = case["locales"].as_str() {
            checker.set_allowed_locales(locales);
        }
        if let Some(level) = case["level"].as_i64() {
            checker
                .set_restriction_level(level)
                .expect("a restriction level");
        }
        if let Some(checks) = case["checks"].as_i64() {
            assert!(checker.set_checks(checks));
        }
        let bytes = text(&case["text"]);
        let answer = checker.is_suspicious(&bytes);
        let recorded = (
            case["suspicious"].as_bool().expect("a bool"),
            case["code"].as_i64().expect("a code"),
        );
        if answer != recorded {
            mismatches.push(format!(
                "{:?} checks {} level {} locales {}: {answer:?}, PHP {recorded:?}",
                String::from_utf8_lossy(&bytes),
                case["checks"],
                case["level"],
                case["locales"]
            ));
        }
    }
    report(&mismatches);
}

#[test]
fn set_restriction_level_refuses_other_values() {
    let mut checker = Spoofchecker::new();
    let error = checker
        .set_restriction_level(5)
        .err()
        .map(|error| error.to_string());
    assert_eq!(
        error.as_deref(),
        Some(
            "ValueError: Spoofchecker::setRestrictionLevel(): Argument #1 ($level) must be one of \
             Spoofchecker::ASCII, Spoofchecker::SINGLE_SCRIPT_RESTRICTIVE, \
             Spoofchecker::HIGHLY_RESTRICTIVE, Spoofchecker::MODERATELY_RESTRICTIVE, \
             Spoofchecker::MINIMALLY_RESTRICTIVE, or Spoofchecker::UNRESTRICTIVE"
        )
    );
}

#[test]
fn set_checks_keeps_the_checks_for_other_bits() {
    let mut checker = Spoofchecker::new();
    assert!(!checker.set_checks(0x1_0000));
    assert!(!checker.set_checks(-1));
    // the default checks are kept
    assert_eq!(checker.is_suspicious("aπ".as_bytes()), (true, 16));
    assert!(checker.set_checks(0x4000_0000));
    assert_eq!(checker.is_suspicious("aπ".as_bytes()), (false, 0));
}
