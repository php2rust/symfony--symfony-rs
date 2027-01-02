//! Port of RegexTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/RegexTest.php

use php2rs_rustfony_validator::constraints::Normalizer;
use php2rs_rustfony_validator::constraints::regex::{Regex, RegexOptions};
use php2rs_rustfony_validator::exception::{Class, Error};

fn pattern(pattern: &str) -> RegexOptions {
    RegexOptions {
        pattern: Some(pattern.to_owned()),
        ..RegexOptions::default()
    }
}

#[test]
fn testConstraintGetDefaultOption() -> Result<(), Error> {
    let constraint = Regex::new(pattern("/^[0-9]+$/"))?;
    assert_eq!(constraint.pattern, "/^[0-9]+$/");
    Ok(())
}

/// `provideHtmlPatterns()`: pattern, HTML pattern, `match`.
fn provide_html_patterns() -> Vec<(&'static str, Option<&'static str>, bool)> {
    vec![
        // HTML5 wraps the pattern in ^(?:pattern)$
        ("/^[0-9]+$/", Some("[0-9]+"), true),
        ("/[0-9]+$/", Some(".*[0-9]+"), true),
        ("/^[0-9]+/", Some("[0-9]+.*"), true),
        ("/[0-9]+/", Some(".*[0-9]+.*"), true),
        // We need a smart way to allow matching of patterns that contain
        // ^ and $ at various sub-clauses of an or-clause
        // .*(pattern).* seems to work correctly
        ("/[0-9]$|[a-z]+/", Some(".*([0-9]$|[a-z]+).*"), true),
        ("/[0-9]$|^[a-z]+/", Some(".*([0-9]$|^[a-z]+).*"), true),
        ("/^[0-9]|[a-z]+$/", Some(".*(^[0-9]|[a-z]+$).*"), true),
        // Unescape escaped delimiters
        ("/^[0-9]+\\/$/", Some("[0-9]+/"), true),
        ("#^[0-9]+\\#$#", Some("[0-9]+#"), true),
        // An escaped $ is a literal character, not an anchor
        ("/^[0-9]+\\$/", Some("[0-9]+\\$.*"), true),
        ("/^[0-9]+\\$$/", Some("[0-9]+\\$"), true),
        ("/[0-9]+\\$/", Some(".*[0-9]+\\$.*"), true),
        // An escaped backslash does not escape the $ that follows it
        ("/^[0-9]+\\\\$/", Some("[0-9]+\\\\"), true),
        // Cannot be converted
        ("/^[0-9]+$/i", None, true),
        // Inverse matches are simple, just wrap in
        // ((?!pattern).)*
        ("/^[0-9]+$/", Some("((?!^[0-9]+$).)*"), false),
        ("/[0-9]+$/", Some("((?![0-9]+$).)*"), false),
        ("/^[0-9]+/", Some("((?!^[0-9]+).)*"), false),
        ("/[0-9]+/", Some("((?![0-9]+).)*"), false),
        ("/[0-9]$|[a-z]+/", Some("((?![0-9]$|[a-z]+).)*"), false),
        ("/[0-9]$|^[a-z]+/", Some("((?![0-9]$|^[a-z]+).)*"), false),
        ("/^[0-9]|[a-z]+$/", Some("((?!^[0-9]|[a-z]+$).)*"), false),
        ("/^[0-9]+\\/$/", Some("((?!^[0-9]+/$).)*"), false),
        ("#^[0-9]+\\#$#", Some("((?!^[0-9]+#$).)*"), false),
        ("/^[0-9]+$/i", None, false),
    ]
}

#[test]
fn testGetHtmlPattern() -> Result<(), Error> {
    for (regex, html_pattern, r#match) in provide_html_patterns() {
        let constraint = Regex::new(RegexOptions {
            r#match: Some(r#match),
            ..pattern(regex)
        })?;
        assert_eq!(constraint.pattern, regex);
        assert_eq!(
            constraint.get_html_pattern().as_deref(),
            html_pattern,
            "{regex}"
        );
    }
    Ok(())
}

#[test]
fn testGetCustomHtmlPattern() -> Result<(), Error> {
    let constraint = Regex::new(RegexOptions {
        html_pattern: Some("foobar".to_owned()),
        ..pattern("((?![0-9]$|[a-z]+).)*")
    })?;
    assert_eq!(constraint.pattern, "((?![0-9]$|[a-z]+).)*");
    assert_eq!(constraint.get_html_pattern().as_deref(), Some("foobar"));
    Ok(())
}

#[test]
fn testNormalizerCanBeSet() -> Result<(), Error> {
    let trim = Normalizer::trim();
    let regex = Regex::new(RegexOptions {
        normalizer: Some(trim.clone()),
        ..pattern("/^[0-9]+$/")
    })?;
    assert_eq!(regex.normalizer, Some(trim));
    Ok(())
}

#[test]
fn testMissingPattern() {
    let Err(error) = Regex::new(RegexOptions::default()) else {
        panic!("expected a MissingOptionsException");
    };
    assert!(matches!(error.class, Class::MissingOptions(_)));
    assert!(error.message.contains(&format!(
        "The options \"pattern\" must be set for constraint \"{}\".",
        Regex::CLASS
    )));
}

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("RegexDummy");

    let a: Regex = property_constraint(&metadata, "a");
    assert_eq!(a.pattern, "/^[0-9]+$/");
    assert!(a.r#match);
    assert_eq!(a.normalizer, None);

    let b: Regex = property_constraint(&metadata, "b");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.pattern, "/^[0-9]+$/");
    assert_eq!(b.html_pattern.as_deref(), Some("[0-9]+"));
    assert!(!b.r#match);
    assert_eq!(b.base.groups(), default_groups("RegexDummy"));

    let c: Regex = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}
