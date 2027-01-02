//! Port of Symfony\Component\WebLink\Tests\HttpHeaderParserTest.php.
//!
//! Upstream: symfony/web-link Tests/HttpHeaderParserTest.php

use std::sync::Arc;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_web_link::HttpHeaderParser;
use rstest::rstest;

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
#[case::backslashes_in_attribute_value(
    r#"</foo>; rel="alternate"; title="C:\\temp\\new, \a\101\x41""#,
    &["alternate"],
    &[("title", r"C:\temp\new, a101x41")],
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
#[case::extended_attribute_before_rel(
    "</foo>; title*=UTF-8'de'n%c3%a4chstes%20Kapitel; rel=\"next\"",
    &["next"],
    &[("title*", "UTF-8'de'n%c3%a4chstes%20Kapitel")],
)]
#[case::attribute_names_with_token_characters(
    "</foo>; rel=\"next\"; ext.name=a; x~y=\"b\"; title*=UTF-8''c",
    &["next"],
    &[("ext.name", "a"), ("x~y", "b"), ("title*", "UTF-8''c")],
)]
#[case::attribute_names_are_case_insensitive(
    r#"</foo>; REL="next"; Title="Hello"; HrefLang=fr"#,
    &["next"],
    &[("title", "Hello"), ("hreflang", "fr")],
)]
#[case::relation_types_are_case_insensitive(
    r#"</foo>; rel="Next PRELOAD next""#,
    &["next", "preload"],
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

/// The `empty_quoted_attribute_value` row of `provideHeaderParsingCases()`.
#[test]
fn an_empty_quoted_value_is_kept() {
    let links = HttpHeaderParser::new()
        .parse(&[r#"</foo>; rel="alternate"; title=""; hreflang"#])
        .get_links();

    assert_eq!(1, links.len());
    assert_eq!("/foo", links[0].get_href());
    assert_eq!(vec!["alternate"], links[0].get_rels());
    assert_eq!(
        &attributes(&[("title", string("")), ("hreflang", Value::Bool(true))]),
        links[0].get_attributes()
    );
}

#[test]
fn testParseDoesNotCarryRelsOverToTheNextLink() {
    let links = HttpHeaderParser::new()
        .parse(&[r#"</1>; rel="next", </2>, </3>; title="Hello""#])
        .get_links();

    assert_eq!(3, links.len());
    assert_eq!(vec!["next"], links[0].get_rels());
    assert_eq!(0, links[1].get_rels().len());
    assert_eq!(0, links[2].get_rels().len());
    assert_eq!(
        &attributes(&[("title", string("Hello"))]),
        links[2].get_attributes()
    );
}

#[test]
fn testParsedLinksAndProviderCanEvolve() {
    let provider = HttpHeaderParser::new()
        .parse(&[r#"</1>; rel="next prev"; title="One", </2>; title="Two""#]);
    let links = provider.get_links();

    let left = provider.without_link(&links[0]).get_links();
    assert_eq!(1, left.len());
    assert!(Arc::ptr_eq(&links[1], &left[0]));
    assert_eq!(vec!["prev"], links[0].without_rel("next").get_rels());
    assert_eq!(
        &PhpArray::new(),
        links[0].without_attribute("title").get_attributes()
    );
}

/// `provideHeadersOfGrowingSize()`: a header and one 16 times longer.
#[rstest]
#[case::links("<>".repeat(1250), "<>".repeat(20000), 20000)]
#[case::parameters(parameters(250), parameters(4000), 20)]
fn testParseTimeGrowsLinearly(
    #[case] header: String,
    #[case] sixteen_times_longer_header: String,
    #[case] link_count: usize,
) {
    let parser = HttpHeaderParser::new();
    let time = |header: &str, times: usize| {
        let start = Instant::now();
        for _ in 0..times {
            let _ = parser.parse(&[header]);
        }
        start.elapsed()
    };

    assert_eq!(
        link_count,
        parser
            .parse(&[&sixteen_times_longer_header])
            .get_links()
            .len()
    );

    // Linear parsing takes as long for the long header as for 16 short
    // ones, quadratic parsing takes 16 times longer.
    let (mut short_time, mut long_time) = (Duration::MAX, Duration::MAX);
    for _ in 0..5 {
        short_time = short_time.min(time(&header, 16));
        long_time = long_time.min(time(&sixteen_times_longer_header, 1));
        if long_time < 4 * short_time {
            break;
        }
    }
    assert!(long_time < 4 * short_time, "{long_time:?} {short_time:?}");
}

fn parameters(count: usize) -> String {
    let link: String = std::iter::once("<>".to_owned())
        .chain((1..=count).map(|i| format!(";p{i}")))
        .collect();
    vec![link; 20].join(", ")
}

#[test]
fn testParseExtendedAttributesOfSeveralLinks() {
    let links = HttpHeaderParser::new()
        .parse(&["</TheBook/chapter2>; rel=\"previous\"; title*=UTF-8'de'letztes%20Kapitel, </TheBook/chapter4>; rel=\"next\"; title*=UTF-8'de'n%c3%a4chstes%20Kapitel"])
        .get_links();

    assert_eq!(2, links.len());
    for (link, href, rel, title) in [
        (
            &links[0],
            "/TheBook/chapter2",
            "previous",
            "UTF-8'de'letztes%20Kapitel",
        ),
        (
            &links[1],
            "/TheBook/chapter4",
            "next",
            "UTF-8'de'n%c3%a4chstes%20Kapitel",
        ),
    ] {
        assert_eq!(href, link.get_href());
        assert_eq!(vec![rel], link.get_rels());
        assert_eq!(
            &attributes(&[("title*", string(title))]),
            link.get_attributes()
        );
    }
}
