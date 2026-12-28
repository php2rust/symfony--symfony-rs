//! Port of Tests/Reference/W3CReferenceTest.php: the reference lists
//! match upstream's fixtures (copied to tests/fixtures).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Tests/Reference/W3CReferenceTest.php

use php2rs_rustfony_html_sanitizer::reference::{ATTRIBUTES, BODY_ELEMENTS, HEAD_ELEMENTS};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `getResourceData()`.
fn resource_data(name: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

#[test]
fn testElements() -> TestResult {
    let mut reference: Vec<String> = HEAD_ELEMENTS
        .iter()
        .chain(BODY_ELEMENTS)
        .map(|(name, _)| (*name).to_owned())
        .collect();
    reference.sort();
    assert_eq!(
        resource_data("baseline-element-allow-list.json")?,
        reference
    );
    Ok(())
}

#[test]
fn testAttributes() -> TestResult {
    let reference: Vec<String> = ATTRIBUTES
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect();
    assert_eq!(
        resource_data("baseline-attribute-allow-list.json")?,
        reference
    );
    Ok(())
}
