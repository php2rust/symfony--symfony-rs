//! Port of Symfony\Component\WebLink\Tests\LinkTemplateHeaderParserTest.php.
//!
//! Upstream: symfony/web-link Tests/LinkTemplateHeaderParserTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_web_link::{Link, LinkTemplateHeaderParser, LinkTemplateHeaderSerializer};
use rstest::rstest;

use crate::assert_time_grows_linearly;

fn parse(header: &str) -> Vec<Arc<Link>> {
    LinkTemplateHeaderParser::new().parse(&[header]).get_links()
}

#[test]
fn testParseEmpty() {
    assert_eq!(
        parse(""),
        [] as [std::sync::Arc<php2rs_rustfony_web_link::Link>; 0]
    );
    assert_eq!(
        parse("   "),
        [] as [std::sync::Arc<php2rs_rustfony_web_link::Link>; 0]
    );
}

#[test]
fn testParse() {
    let links = parse(r#""/{username}"; rel="item""#);

    assert_eq!(1, links.len());
    assert_eq!("/{username}", links[0].get_href());
    assert!(links[0].is_templated());
    assert_eq!(vec!["item"], links[0].get_rels());
    assert_eq!(&PhpArray::new(), links[0].get_attributes());
}

#[test]
fn testParseSeveralHeaders() {
    let provider = LinkTemplateHeaderParser::new().parse(&[
        r#""/{username}"; rel="item""#,
        r##""/books/{book_id}/author"; rel="author"; anchor="#{book_id}""##,
    ]);
    let links = provider.get_links();

    assert_eq!(2, links.len());
    assert_eq!(vec!["item"], links[0].get_rels());
    assert_eq!("/books/{book_id}/author", links[1].get_href());
    assert_eq!(vec!["author"], links[1].get_rels());
    assert_eq!(
        &php_array!["anchor" => "#{book_id}"],
        links[1].get_attributes()
    );
}

#[test]
fn testParseSeveralRelations() {
    let links = parse(r#""/{username}"; rel="alternate  next""#);

    assert_eq!(vec!["alternate", "next"], links[0].get_rels());
}

#[test]
fn testParseWithoutRelation() {
    let links = parse(r#""/{username}""#);

    assert_eq!(1, links.len());
    assert_eq!(links[0].get_rels(), [] as [std::string::String; 0]);
}

#[test]
fn testParseVarBase() {
    let links = parse(
        r#""/widgets/{widget_id}"; rel="https://example.org/rel/widget"; var-base="https://example.org/vars/""#,
    );

    assert_eq!(vec!["https://example.org/rel/widget"], links[0].get_rels());
    assert_eq!(
        &php_array!["var-base" => "https://example.org/vars/"],
        links[0].get_attributes()
    );
}

#[rstest]
#[case::string(r#""/{id}"; title="Hello""#, php_array!["title" => "Hello"])]
#[case::escaped_string(
    r#""/{id}"; title="a \"quoted\" \\ value""#,
    php_array!["title" => r#"a "quoted" \ value"#]
)]
#[case::display_string(
    r#""/{id}"; title=%"Bj%c3%b6rn J%c3%a4rnsida""#,
    php_array!["title" => "Björn Järnsida"]
)]
#[case::token(r#""/{id}"; type=text/html"#, php_array!["type" => "text/html"])]
#[case::true_boolean(r#""/{id}"; nopush"#, php_array!["nopush" => true])]
#[case::explicit_boolean(
    r#""/{id}"; nopush=?1; nofollow=?0"#,
    php_array!["nopush" => true, "nofollow" => false]
)]
#[case::integer(r#""/{id}"; weight=42"#, php_array!["weight" => 42_i64])]
#[case::decimal(r#""/{id}"; pr=0.7"#, php_array!["pr" => 0.7])]
#[case::negative_integer(r#""/{id}"; weight=-42"#, php_array!["weight" => -42_i64])]
#[case::spaces_after_the_semicolon(
    r#""/{id}";   title="Hello""#,
    php_array!["title" => "Hello"]
)]
#[case::last_occurrence_wins(r#""/{id}"; title="a"; title="b""#, php_array!["title" => "b"])]
fn testParseParameterTypes(#[case] header: &str, #[case] expected_attributes: PhpArray) {
    let links = parse(header);

    assert_eq!(1, links.len());
    assert_eq!(&expected_attributes, links[0].get_attributes());
}

#[rstest]
#[case::unterminated_string(r#""/{id}"#)]
#[case::unterminated_display_string(r#"%"/{id}"#)]
#[case::invalid_percent_encoded_byte(r#"%"%zz""#)]
#[case::invalid_utf_8_display_string(r#"%"%ff""#)]
#[case::member_is_not_a_string(r#"/{id}; rel="item""#)]
#[case::trailing_comma(r#""/{id}"; rel="item","#)]
#[case::missing_comma(r#""/{id}" "/{name}""#)]
#[case::uppercase_parameter_key(r#""/{id}"; REL="item""#)]
#[case::missing_parameter_key(r#""/{id}"; ="item""#)]
#[case::invalid_escape_sequence(r#""/{id}"; title="a\nb""#)]
#[case::byte_sequence_parameter(r#""/{id}"; sig=:cHJldGVuZCB0aGlzIGlzIGJpbmFyeQ==:"#)]
#[case::decimal_with_a_13_digit_integer_part(r#""/{id}"; pr=1234567890123.5"#)]
#[case::decimal_with_a_4_digit_fraction(r#""/{id}"; pr=2.5000"#)]
#[case::sixteen_digit_integer(r#""/{id}"; weight=1234567890123456"#)]
fn testParseInvalidHeaderIsIgnored(#[case] header: &str) {
    assert_eq!(
        parse(header),
        [] as [std::sync::Arc<php2rs_rustfony_web_link::Link>; 0]
    );
}

#[test]
fn testParseIgnoresTheWholeHeaderWhenOneMemberIsInvalid() {
    assert_eq!(
        parse(r#""/{id}"; rel="item", nope"#),
        [] as [std::sync::Arc<php2rs_rustfony_web_link::Link>; 0]
    );
}

#[test]
fn testParseIgnoresARelParameterThatIsNotAString() {
    let links = parse(r#""/{id}"; rel=42; title="Hello""#);

    assert_eq!(1, links.len());
    assert_eq!(links[0].get_rels(), [] as [std::string::String; 0]);
    assert_eq!(&php_array!["title" => "Hello"], links[0].get_attributes());
}

/// `provideHeadersOfGrowingSize()`: a header and one 16 times longer.
#[rstest]
#[case::links(links(1250), links(20000), 20000)]
#[case::parameters(parameters(250), parameters(4000), 20)]
fn testParseTimeGrowsLinearly(
    #[case] input: String,
    #[case] sixteen_times_longer_input: String,
    #[case] link_count: usize,
) {
    assert_eq!(link_count, parse(&sixteen_times_longer_input).len());
    assert_time_grows_linearly(
        |input| {
            let _ = LinkTemplateHeaderParser::new().parse(&[input]);
        },
        &input,
        &sixteen_times_longer_input,
    );
}

fn links(count: usize) -> String {
    vec![r#""/a""#; count].join(", ")
}

fn parameters(count: usize) -> String {
    let parameters = (1..=count).fold(String::new(), |parameters, i| {
        parameters + &format!(";p{i}")
    });
    vec![format!("\"/a\"{parameters}"); 20].join(", ")
}

#[test]
fn testRoundTrip() {
    let links = [
        Link::new(Some("item"), "/{username}").with_attribute("title", "Björn Järnsida"),
        Link::new(Some("author"), "/books/{book_id}/author").with_attribute("anchor", "#{book_id}"),
    ];

    let header = LinkTemplateHeaderSerializer::new()
        .serialize(&links)
        .unwrap()
        .unwrap();

    assert_eq!(links.map(Arc::new).to_vec(), parse(&header));
}
