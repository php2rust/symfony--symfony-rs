//! Port of RegexTest.php. testAttributes waits for the `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/RegexTest.php

use symfony_validator::constraints::Normalizer;
use symfony_validator::constraints::regex::{Regex, RegexOptions};
use symfony_validator::exception::{Class, Error};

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
