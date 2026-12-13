//! Port of Symfony\Component\WebLink\Tests\HttpHeaderParserTest.php.
//!
//! Upstream: symfony/web-link Tests/HttpHeaderParserTest.php

use php_value::{Key, PhpArray, PhpString, Value};
use rstest::rstest;
use symfony_web_link::HttpHeaderParser;

fn string(s: &str) -> Value {
    Value::String(PhpString::from(s))
}

fn attributes(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(Key::from(*key), value.clone());
    }
    array
}

#[test]
fn testParse() {
    let parser = HttpHeaderParser::new();

    let header = [
        r#"</1>; rel="prerender",</2>; rel="dns-prefetch"; pr="0.7",</3>; rel="preload"; as="script""#,
        r#"</4>; rel="preload"; as="image"; nopush,</5>; rel="alternate next"; hreflang="fr"; hreflang="de"; title="Hello""#,
    ];
    let provider = parser.parse(&header);
    let links = provider.get_links();

    assert_eq!(5, links.len());

    assert_eq!(vec!["prerender"], links[0].get_rels());
    assert_eq!("/1", links[0].get_href());
    assert_eq!(&PhpArray::new(), links[0].get_attributes());

    assert_eq!(vec!["dns-prefetch"], links[1].get_rels());
    assert_eq!("/2", links[1].get_href());
    assert_eq!(
        &attributes(&[("pr", string("0.7"))]),
        links[1].get_attributes()
    );

    assert_eq!(vec!["preload"], links[2].get_rels());
    assert_eq!("/3", links[2].get_href());
    assert_eq!(
        &attributes(&[("as", string("script"))]),
        links[2].get_attributes()
    );

    assert_eq!(vec!["preload"], links[3].get_rels());
    assert_eq!("/4", links[3].get_href());
    assert_eq!(
        &attributes(&[("as", string("image")), ("nopush", Value::Bool(true))]),
        links[3].get_attributes()
    );

    assert_eq!(vec!["alternate", "next"], links[4].get_rels());
    assert_eq!("/5", links[4].get_href());
    assert_eq!(
        &attributes(&[
            (
                "hreflang",
                Value::Array(PhpArray::list([string("fr"), string("de")]))
            ),
            ("title", string("Hello")),
        ]),
        links[4].get_attributes()
    );
}

#[test]
fn testParseEmpty() {
    let parser = HttpHeaderParser::new();
    let provider = parser.parse(&[""]);
    assert_eq!(0, provider.get_links().len());
}

/// `provideHeaderParsingCases()`.
#[rstest]
#[case::double_quotes_in_attribute_value(
    r#"</foo>; rel="alternate"; title="\"escape me\" \"already escaped\" \"\"\"""#,
    &["alternate"],
    &[("title", r#""escape me" "already escaped" """"#)],
)]
#[case::unquoted_attribute_value(
    "</foo>; rel=alternate; type=text/html",
    &["alternate"],
    &[("type", "text/html")],
)]
#[case::attribute_with_punctuation(
    r#"</foo>; rel="alternate"; title=">; hello, world; test:case""#,
    &["alternate"],
    &[("title", ">; hello, world; test:case")],
)]
#[case::no_rel("</foo>; type=text/html", &[], &[("type", "text/html")])]
#[case::empty_rel("</foo>; rel", &[], &[])]
#[case::multiple_rel_attributes_get_first(
    r#"</foo>; rel="alternate" rel="next""#,
    &["alternate"],
    &[],
)]
fn testParseVariousAttributes(
    #[case] header: &str,
    #[case] expected_rels: &[&str],
    #[case] expected_attributes: &[(&str, &str)],
) {
    let parser = HttpHeaderParser::new();
    let links = parser.parse(&[header]).get_links();

    assert_eq!(1, links.len());
    assert_eq!("/foo", links[0].get_href());
    assert_eq!(expected_rels, links[0].get_rels());
    let expected: Vec<(&str, Value)> = expected_attributes
        .iter()
        .map(|(key, value)| (*key, string(value)))
        .collect();
    assert_eq!(&attributes(&expected), links[0].get_attributes());
}
