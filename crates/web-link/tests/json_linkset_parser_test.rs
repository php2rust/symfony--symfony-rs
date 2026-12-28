//! Port of Symfony\Component\WebLink\Tests\JsonLinksetParserTest.php.
//!
//! Upstream: symfony/web-link Tests/JsonLinksetParserTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_web_link::exception::INVALID_ARGUMENT_EXCEPTION;
use php2rs_rustfony_web_link::{JsonLinksetParser, JsonLinksetSerializer, Link};
use rstest::rstest;

use crate::assert_time_grows_linearly;

fn parse(document: &str) -> Vec<Arc<Link>> {
    JsonLinksetParser::new()
        .parse(document)
        .unwrap()
        .get_links()
}

fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|value| Value::from(*value)))
}

#[test]
fn testParseEmptyLinkset() {
    assert_eq!(
        parse(r#"{"linkset": []}"#),
        [] as [std::sync::Arc<php2rs_rustfony_web_link::Link>; 0]
    );
}

#[test]
fn testParseSingleLink() {
    let links = parse(
        r#"{"linkset": [
            {"anchor": "https://example.net/bar", "next": [{"href": "https://example.com/foo"}]}
        ]}"#,
    );

    assert_eq!(1, links.len());
    assert_eq!(vec!["next"], links[0].get_rels());
    assert_eq!("https://example.com/foo", links[0].get_href());
    assert_eq!(
        &php_array!["anchor" => "https://example.net/bar"],
        links[0].get_attributes()
    );
}

#[test]
fn testParseWithoutAnchor() {
    let links = parse(r#"{"linkset": [{"next": [{"href": "https://example.com/foo"}]}]}"#);

    assert_eq!(1, links.len());
    assert_eq!(&PhpArray::new(), links[0].get_attributes());
}

#[test]
fn testParseSeveralContextsAndTargets() {
    let links = parse(
        r#"{"linkset": [
            {"anchor": "https://example.net/bar", "item": [
                {"href": "https://example.com/foo1"},
                {"href": "https://example.com/foo2"}
            ]},
            {"anchor": "https://example.net/boo", "https://example.com/relations/baz": [
                {"href": "https://example.com/foo3"}
            ]}
        ]}"#,
    );

    assert_eq!(3, links.len());
    assert_eq!(vec!["item"], links[0].get_rels());
    assert_eq!("https://example.com/foo1", links[0].get_href());
    assert_eq!(vec!["item"], links[1].get_rels());
    assert_eq!("https://example.com/foo2", links[1].get_href());
    assert_eq!(
        vec!["https://example.com/relations/baz"],
        links[2].get_rels()
    );
    assert_eq!(
        &php_array!["anchor" => "https://example.net/boo"],
        links[2].get_attributes()
    );
}

#[test]
fn testParseTargetAttributesDefinedByWebLinking() {
    let links = parse(
        r#"{"linkset": [
            {"next": [{
                "href": "https://example.com/foo",
                "type": "text/html",
                "media": "screen",
                "hreflang": ["en", "de"]
            }]}
        ]}"#,
    );

    assert_eq!(
        &php_array![
            "type" => "text/html",
            "media" => "screen",
            "hreflang" => list(&["en", "de"]),
        ],
        links[0].get_attributes()
    );
}

#[test]
fn testParseUnwrapsSingleValuedArrays() {
    let links = parse(
        r#"{"linkset": [{"next": [{"href": "/foo", "hreflang": ["en"], "foo": ["foovalue"]}]}]}"#,
    );

    assert_eq!(
        &php_array!["hreflang" => "en", "foo" => "foovalue"],
        links[0].get_attributes()
    );
}

#[test]
fn testParseInternationalizedTargetAttributes() {
    let links = parse(
        r#"{"linkset": [
            {"next": [{
                "href": "https://example.com/foo",
                "title": "Next chapter",
                "title*": [{"value": "nächstes Kapitel", "language": "de"}],
                "baz*": [{"value": "bazvalue"}]
            }]}
        ]}"#,
    );

    assert_eq!(
        &php_array![
            "title" => "Next chapter",
            "title*" => "UTF-8'de'n%C3%A4chstes%20Kapitel",
            "baz*" => "UTF-8''bazvalue",
        ],
        links[0].get_attributes()
    );
}

#[test]
fn testParseRepeatedInternationalizedTargetAttributes() {
    let links = parse(
        r#"{"linkset": [{"next": [{"href": "/foo", "title*": [{"value": "a", "language": "en"}, {"value": "b", "language": "fr"}]}]}]}"#,
    );

    assert_eq!(
        &php_array!["title*" => list(&["UTF-8'en'a", "UTF-8'fr'b"])],
        links[0].get_attributes()
    );
}

#[test]
fn testParseCastsScalarAttributesToStrings() {
    let links =
        parse(r#"{"linkset": [{"next": [{"href": "/foo", "pr": [0.7], "nopush": [true]}]}]}"#);

    assert_eq!(
        &php_array!["pr" => "0.7", "nopush" => "1"],
        links[0].get_attributes()
    );
}

#[test]
fn testParseIgnoresExtensionsThatAreNotTargetAttributes() {
    let links =
        parse(r#"{"linkset": [{"next": [{"href": "/foo"}]}], "meta": {"generated": "today"}}"#);

    assert_eq!(1, links.len());
    assert_eq!("/foo", links[0].get_href());
}

#[test]
fn testRoundTrip() {
    let link = Link::new(Some("next"), "https://example.com/foo")
        .with_attribute("anchor", "https://example.net/bar")
        .with_attribute("type", "text/html")
        .with_attribute("hreflang", list(&["en", "de"]))
        .with_attribute("title", "Next chapter")
        .with_attribute("bar", list(&["barone", "bartwo"]));

    let document = JsonLinksetSerializer::new().serialize([&link], 0).unwrap();

    assert_eq!(vec![Arc::new(link)], parse(&document));
}

/// `provideDocumentsOfGrowingSize()`: a document and one 16 times longer.
#[rstest]
#[case::targets(targets(1250), targets(20000), 20000)]
#[case::attributes(attributes(250), attributes(4000), 20)]
fn testParseTimeGrowsLinearly(
    #[case] input: String,
    #[case] sixteen_times_longer_input: String,
    #[case] link_count: usize,
) {
    assert_eq!(link_count, parse(&sixteen_times_longer_input).len());
    assert_time_grows_linearly(
        |input| {
            let _ = JsonLinksetParser::new().parse(input);
        },
        &input,
        &sixteen_times_longer_input,
    );
}

fn targets(count: usize) -> String {
    document(r#"{"href":"\/a"}"#, count)
}

fn attributes(count: usize) -> String {
    let attributes = (1..=count).fold(String::new(), |attributes, i| {
        attributes + &format!(r#","a{i}":"b""#)
    });
    document(&format!(r#"{{"href":"\/a"{attributes}}}"#), 20)
}

fn document(target: &str, count: usize) -> String {
    format!(
        r#"{{"linkset":[{{"item":[{}]}}]}}"#,
        vec![target; count].join(",")
    )
}

#[rstest]
#[case::not_json("{", "The link set is not a valid JSON document.")]
#[case::not_an_object(
    "[]",
    "The link set must be a JSON object holding a \"linkset\" member."
)]
#[case::no_linkset_member(
    r#"{"links": []}"#,
    "The link set must be a JSON object holding a \"linkset\" member."
)]
#[case::context_is_not_an_object(
    r#"{"linkset": ["nope"]}"#,
    "Each member of the \"linkset\" array must be a link context object."
)]
#[case::anchor_is_not_a_string(
    r#"{"linkset": [{"anchor": 42}]}"#,
    "The \"anchor\" member of a link context object must be a string."
)]
#[case::targets_are_not_an_array(
    r#"{"linkset": [{"next": "/foo"}]}"#,
    "The \"next\" member of a link context object must be an array of link target objects."
)]
#[case::target_without_href(
    r#"{"linkset": [{"next": [{"type": "text/html"}]}]}"#,
    "Each link target object of the \"next\" relation type must hold an \"href\" member."
)]
#[case::href_is_not_a_string(
    r#"{"linkset": [{"next": [{"href": 42}]}]}"#,
    "Each link target object of the \"next\" relation type must hold an \"href\" member."
)]
#[case::internationalized_attribute_without_value(
    r#"{"linkset": [{"next": [{"href": "/foo", "title*": [{"language": "de"}]}]}]}"#,
    "The \"title*\" target attribute must hold objects with a \"value\" member."
)]
#[case::internationalized_attribute_with_an_invalid_language(
    r#"{"linkset": [{"next": [{"href": "/foo", "title*": [{"value": "a", "language": 42}]}]}]}"#,
    "The \"language\" member of the \"title*\" target attribute must be a string."
)]
#[case::attribute_holding_an_object(
    r#"{"linkset": [{"next": [{"href": "/foo", "foo": [{"bar": "baz"}]}]}]}"#,
    "The \"foo\" target attribute must hold string values."
)]
fn testParseInvalidDocument(#[case] document: &str, #[case] expected_message: &str) {
    let error = JsonLinksetParser::new().parse(document).unwrap_err();

    assert_eq!(INVALID_ARGUMENT_EXCEPTION, error.class);
    assert_eq!(expected_message, error.message.to_string_lossy());
}
