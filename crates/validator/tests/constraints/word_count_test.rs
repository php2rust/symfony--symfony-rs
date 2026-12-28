//! Port of WordCountTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/WordCountTest.php

use php2rs_rustfony_validator::constraints::word_count::{WordCount, WordCountOptions};
use php2rs_rustfony_validator::exception::{Class, Error};

fn word_count(
    min: Option<i64>,
    max: Option<i64>,
    locale: Option<&str>,
) -> Result<WordCount, Error> {
    WordCount::new(WordCountOptions {
        min,
        max,
        locale: locale.map(str::to_owned),
        ..WordCountOptions::default()
    })
}

fn assert_definition_error(result: Result<WordCount, Error>, message: &str) {
    let error = result.err();
    assert!(
        matches!(&error, Some(e) if matches!(e.class, Class::ConstraintDefinition) && e.message == message),
        "{error:?}"
    );
}

const MIN_POSITIVE: &str = "The \"Symfony\\Component\\Validator\\Constraints\\WordCount\" constraint requires the min word count to be a positive integer if set.";
const MAX_POSITIVE: &str = "The \"Symfony\\Component\\Validator\\Constraints\\WordCount\" constraint requires the max word count to be a positive integer if set.";

#[test]
fn testLocaleIsSet() -> Result<(), Error> {
    let word_count = word_count(Some(1), None, Some("en"))?;

    assert_eq!(word_count.locale.as_deref(), Some("en"));
    Ok(())
}

#[test]
fn testOnlyMinIsSet() -> Result<(), Error> {
    let word_count = word_count(Some(1), None, None)?;

    assert_eq!(word_count.min, Some(1));
    assert_eq!(word_count.max, None);
    assert_eq!(word_count.locale, None);
    Ok(())
}

#[test]
fn testOnlyMaxIsSet() -> Result<(), Error> {
    let word_count = word_count(None, Some(1), None)?;

    assert_eq!(word_count.min, None);
    assert_eq!(word_count.max, Some(1));
    assert_eq!(word_count.locale, None);
    Ok(())
}

#[test]
fn testMinIsNegative() {
    assert_definition_error(word_count(Some(-1), None, None), MIN_POSITIVE);
}

#[test]
fn testMinIsZero() {
    assert_definition_error(word_count(Some(0), None, None), MIN_POSITIVE);
}

#[test]
fn testMaxIsNegative() {
    assert_definition_error(word_count(None, Some(-1), None), MAX_POSITIVE);
}

#[test]
fn testMaxIsZero() {
    assert_definition_error(word_count(None, Some(0), None), MAX_POSITIVE);
}

#[test]
fn testNothingIsSet() {
    let error = word_count(None, None, None).err();
    assert!(
        matches!(&error, Some(e) if matches!(&e.class, Class::MissingOptions(_))
            && e.message == "Either option \"min\" or \"max\" must be given for constraint \"Symfony\\Component\\Validator\\Constraints\\WordCount\"."),
        "{error:?}"
    );
}

#[test]
fn testMaxIsLessThanMin() {
    assert_definition_error(
        word_count(Some(2), Some(1), None),
        "The \"Symfony\\Component\\Validator\\Constraints\\WordCount\" constraint requires the min word count to be less than or equal to the max word count.",
    );
}

#[test]
fn testMinAndMaxAreEquals() -> Result<(), Error> {
    let word_count = word_count(Some(1), Some(1), None)?;

    assert_eq!(word_count.min, Some(1));
    assert_eq!(word_count.max, Some(1));
    assert_eq!(word_count.locale, None);
    Ok(())
}

#[test]
fn testAttributes() {
    use crate::common::{load_attributes, property_constraint};

    let metadata = load_attributes("WordCountDummy");

    let a: WordCount = property_constraint(&metadata, "a");
    assert_eq!(a.min, Some(1));
    assert_eq!(a.max, None);
    assert_eq!(a.locale, None);

    let b: WordCount = property_constraint(&metadata, "b");
    assert_eq!(b.min, Some(2));
    assert_eq!(b.max, Some(5));
    assert_eq!(b.locale, None);

    let c: WordCount = property_constraint(&metadata, "c");
    assert_eq!(c.min, Some(3));
    assert_eq!(c.max, None);
    assert_eq!(c.locale.as_deref(), Some("en"));
}
