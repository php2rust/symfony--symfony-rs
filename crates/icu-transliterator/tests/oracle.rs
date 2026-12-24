//! Upstream: none
//!
//! `Transliterator::create()` and `transliterate()` against ext-intl on
//! ICU 72.1 (`tests/data/oracle.json`, recorded by
//! `oracle/recorders/icu_transliterator.php`).

use php2rs_icu_transliterator::Transliterator;
use serde_json::Value;

#[expect(
    clippy::expect_used,
    reason = "the recorded oracle file is part of the test"
)]
fn oracle() -> Value {
    serde_json::from_str(include_str!("data/oracle.json")).expect("oracle.json")
}

#[test]
fn create_finds_the_transliterators_ext_intl_finds() {
    let oracle = oracle();
    let mut differences = Vec::new();
    for case in oracle["create"].as_array().expect("create") {
        let id = case[0].as_str().expect("id");
        let expected = case[1].as_str();
        let actual = Transliterator::create(id);
        if actual.as_ref().map(Transliterator::id) != expected {
            differences.push(format!(
                "{id}: expected {expected:?}, got {:?}",
                actual.map(|t| t.id().to_owned())
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// `(id, input)` of the cases where the CLDR 49 rules differ from ICU
/// 72's (`tests/data/known_differences.tsv`).
fn known_differences() -> Vec<(&'static str, &'static str)> {
    include_str!("data/known_differences.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some((fields.next()?, fields.next()?))
        })
        .collect()
}

#[test]
fn transliterate_gives_what_ext_intl_gives() {
    let oracle = oracle();
    let mut differences = Vec::new();
    let mut count = 0;
    for case in oracle["transliterate"].as_array().expect("transliterate") {
        let (id, input, expected) = (
            case[0].as_str().expect("id"),
            case[1].as_str().expect("input"),
            case[2].as_str().expect("output"),
        );
        let Some(t) = Transliterator::create(id) else {
            continue;
        };
        count += 1;
        let actual = t.transliterate(input);
        let known = known_differences().contains(&(id, input));
        if (actual != expected) != known {
            differences.push(format!(
                "{id} | {input} | expected {expected} | got {actual} | known difference: {known}"
            ));
        }
    }
    assert!(count > 2_000, "only {count} cases");
    assert!(
        differences.is_empty(),
        "{} of {count} differ:\n{}",
        differences.len(),
        differences.join("\n")
    );
}
