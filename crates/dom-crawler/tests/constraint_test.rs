//! Port of Symfony\Component\DomCrawler\Tests\Test\Constraint\*Test.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Tests/Test/Constraint/CrawlerAnySelectorTextContainsTest.php Tests/Test/Constraint/CrawlerAnySelectorTextSameTest.php Tests/Test/Constraint/CrawlerSelectorAttributeValueSameTest.php Tests/Test/Constraint/CrawlerSelectorExistsTest.php Tests/Test/Constraint/CrawlerSelectorTextContainsTest.php Tests/Test/Constraint/CrawlerSelectorTextSameTest.php

use php2rs_rustfony_dom_crawler::test::constraint::{
    Constraint, CrawlerAnySelectorTextContains, CrawlerAnySelectorTextSame,
    CrawlerSelectorAttributeValueSame, CrawlerSelectorExists, CrawlerSelectorTextContains,
    CrawlerSelectorTextSame,
};
use php2rs_rustfony_dom_crawler::{Crawler, CrawlerInput, Error};

fn crawler(html: &str) -> Crawler {
    Crawler::new(Some(CrawlerInput::from(html)), None, None).unwrap()
}

fn matches(constraint: &mut impl Constraint, html: &str) -> bool {
    constraint.evaluate(&crawler(html), "", true).unwrap()
}

/// `expectException(ExpectationFailedException)` with this message.
fn assert_fails(constraint: &mut impl Constraint, html: &str, message: &str) {
    match constraint.evaluate(&crawler(html), "", false) {
        Err(Error::ExpectationFailed(m)) => assert_eq!(m, message),
        other => panic!("expected ExpectationFailedException, got {other:?}"),
    }
}

#[test]
fn CrawlerAnySelectorTextContainsTest_testConstraint() {
    let mut constraint = CrawlerAnySelectorTextContains::new("ul li", "Foo");

    assert!(matches(&mut constraint, "<ul><li>Foo</li>"));
    assert!(matches(&mut constraint, "<ul><li>Bar</li><li>Foo"));
    assert!(matches(&mut constraint, "<ul><li>Bar</li><li>Foo Bar Baz"));
    assert!(!matches(&mut constraint, "<ul><li>Bar</li><li>Baz"));
}

#[test]
fn CrawlerAnySelectorTextContainsTest_testDoesNotMatchIfNodeDoesContainExpectedText() {
    let mut constraint = CrawlerAnySelectorTextContains::new("ul li", "Foo");

    assert_fails(
        &mut constraint,
        "<ul><li>Bar</li><li>Baz",
        "Failed asserting that the text of any node matching selector \"ul li\" contains \"Foo\".",
    );
}

#[test]
fn CrawlerAnySelectorTextContainsTest_testDoesNotMatchIfNodeDoesNotExist() {
    let mut constraint = CrawlerAnySelectorTextContains::new("ul li", "Foo");

    assert_fails(
        &mut constraint,
        "<html><head><title>Foobar",
        "Failed asserting that the Crawler has a node matching selector \"ul li\".",
    );
}

#[test]
fn CrawlerAnySelectorTextSameTest_testConstraint() {
    let mut constraint = CrawlerAnySelectorTextSame::new("ul li", "Foo");

    assert!(matches(&mut constraint, "<ul><li>Foo</li>"));
    assert!(matches(&mut constraint, "<ul><li>Bar</li><li>Foo"));
    assert!(!matches(&mut constraint, "<ul><li>Bar</li><li>Foo Bar Baz"));
    assert!(!matches(&mut constraint, "<ul><li>Bar</li><li>Baz"));

    assert_fails(
        &mut constraint,
        "<ul><li>Bar</li><li>Baz",
        "Failed asserting that the Crawler has at least a node matching selector \"ul li\" with content \"Foo\".",
    );
}

#[test]
fn CrawlerSelectorAttributeValueSameTest_testConstraint() {
    let mut constraint =
        CrawlerSelectorAttributeValueSame::new("input[name=\"username\"]", "value", "Fabien");
    assert!(matches(
        &mut constraint,
        "<html><body><form><input type=\"text\" name=\"username\" value=\"Fabien\">"
    ));
    assert!(!matches(
        &mut constraint,
        "<html><body><form><input type=\"text\" name=\"username\">"
    ));
    assert!(!matches(&mut constraint, "<html><head><title>Bar"));

    assert_fails(
        &mut constraint,
        "<html><head><title>Bar",
        "Failed asserting that the Crawler has a node matching selector \"input[name=\"username\"]\" with attribute \"value\" of value \"Fabien\".",
    );
}

#[test]
fn CrawlerSelectorExistsTest_testConstraint() {
    let mut constraint = CrawlerSelectorExists::new("title");
    assert!(matches(&mut constraint, "<html><head><title>"));
    let mut constraint = CrawlerSelectorExists::new("h1");
    assert!(!matches(&mut constraint, "<html><head><title>"));

    assert_fails(
        &mut constraint,
        "<html><head><title>",
        "Failed asserting that the Crawler matches selector \"h1\".",
    );
}

#[test]
fn CrawlerSelectorTextContainsTest_testConstraint() {
    let mut constraint = CrawlerSelectorTextContains::new("title", "Foo");
    assert!(matches(&mut constraint, "<html><head><title>Foobar"));
    assert!(!matches(&mut constraint, "<html><head><title>Bar"));
    assert!(!matches(&mut constraint, "<html><head></head><body>Bar"));
}

#[test]
fn CrawlerSelectorTextContainsTest_testDoesNotMatchIfNodeTextIsNotExpectedValue() {
    let mut constraint = CrawlerSelectorTextContains::new("title", "Foo");

    assert_fails(
        &mut constraint,
        "<html><head><title>Bar",
        "Failed asserting that the text \"Bar\" of the node matching selector \"title\" contains \"Foo\".",
    );
}

#[test]
fn CrawlerSelectorTextContainsTest_testDoesNotMatchIfNodeDoesNotExist() {
    let mut constraint = CrawlerSelectorTextContains::new("title", "Foo");

    assert_fails(
        &mut constraint,
        "<html><head></head><body>Bar",
        "Failed asserting that the Crawler has a node matching selector \"title\".",
    );
}

#[test]
fn CrawlerSelectorTextSameTest_testConstraint() {
    let mut constraint = CrawlerSelectorTextSame::new("title", "Foo");
    assert!(matches(&mut constraint, "<html><head><title>Foo"));
    assert!(!matches(&mut constraint, "<html><head><title>Bar"));

    assert_fails(
        &mut constraint,
        "<html><head><title>Bar",
        "Failed asserting that the Crawler has a node matching selector \"title\" with content \"Foo\".",
    );
}
