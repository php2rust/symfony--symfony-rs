//! Port of Symfony\Component\WebLink\Tests\LinkTest.php.
//!
//! Upstream: symfony/web-link Tests/LinkTest.php

use php2rs_compatibility_tools::value::{Key, PhpString, Value};
use php2rs_rustfony_web_link::Link;
use rstest::rstest;

fn google() -> Link {
    Link::default()
        .with_href("http://www.google.com")
        .with_rel("next")
        .with_attribute("me", "you")
}

#[test]
fn testCanSetAndRetrieveValues() {
    let link = google();

    assert_eq!("http://www.google.com", link.get_href());
    assert!(link.get_rels().contains(&"next".to_owned()));
    assert!(link.get_attributes().contains_key(&Key::from("me")));
    assert_eq!(
        Some(&Value::String(PhpString::from("you"))),
        link.get_attributes().get(&Key::from("me"))
    );
}

#[test]
fn testCanRemoveValues() {
    let link = google().without_attribute("me").without_rel("next");

    assert_eq!("http://www.google.com", link.get_href());
    assert!(!link.get_rels().contains(&"next".to_owned()));
    assert!(!link.get_attributes().contains_key(&Key::from("me")));
}

#[test]
fn testMultipleRels() {
    let link = Link::default()
        .with_href("http://www.google.com")
        .with_rel("next")
        .with_rel("reference");

    assert_eq!(2, link.get_rels().len());
    assert!(link.get_rels().contains(&"next".to_owned()));
    assert!(link.get_rels().contains(&"reference".to_owned()));
}

#[test]
fn testConstructor() {
    let link = Link::new(Some("next"), "http://www.google.com");

    assert_eq!("http://www.google.com", link.get_href());
    assert!(link.get_rels().contains(&"next".to_owned()));
}

/// `templatedHrefProvider()`.
#[rstest]
#[case::_0("http://www.google.com/{param}/foo")]
#[case::_1("http://www.google.com/foo?q={param}")]
fn testTemplated(#[case] href: &str) {
    let link = Link::default().with_href(href);

    assert!(link.is_templated());
}

/// `notTemplatedHrefProvider()`.
#[rstest]
#[case::_0("http://www.google.com/foo")]
#[case::_1("/foo/bar/baz")]
fn testNotTemplated(#[case] href: &str) {
    let link = Link::default().with_href(href);

    assert!(!link.is_templated());
}
