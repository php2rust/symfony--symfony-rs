//! Port of Tests/HtmlSanitizerCustomTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Tests/HtmlSanitizerCustomTest.php

use std::sync::Arc;

use php2rs_rustfony_html_sanitizer::parser::{NativeParser, ParsedNode, Parser};
use php2rs_rustfony_html_sanitizer::{AttributeSanitizer, HtmlSanitizer, HtmlSanitizerConfig};
use rstest::rstest;

/// The anonymous sanitizer of `testCustomAttributeSanitizer`.
#[derive(Debug)]
struct NewValueSanitizer;

impl AttributeSanitizer for NewValueSanitizer {
    fn supported_elements(&self) -> Option<Vec<String>> {
        Some(vec!["div".to_owned()])
    }

    fn supported_attributes(&self) -> Option<Vec<String>> {
        Some(vec!["data-attr".to_owned()])
    }

    fn sanitize_attribute(
        &self,
        _: &str,
        _: &str,
        _: &str,
        _: &HtmlSanitizerConfig,
    ) -> Option<String> {
        Some("new value".to_owned())
    }
}

/// The anonymous sanitizer of `testWildcardAttributeSanitizerIsCalled`:
/// `strrev($value)`.
#[derive(Debug)]
struct ReverseSanitizer;

impl AttributeSanitizer for ReverseSanitizer {
    fn supported_elements(&self) -> Option<Vec<String>> {
        None
    }

    fn supported_attributes(&self) -> Option<Vec<String>> {
        None
    }

    fn sanitize_attribute(
        &self,
        _: &str,
        _: &str,
        value: &str,
        _: &HtmlSanitizerConfig,
    ) -> Option<String> {
        Some(value.chars().rev().collect())
    }
}

/// `sanitize()`.
fn sanitize(config: HtmlSanitizerConfig, input: &str) -> String {
    HtmlSanitizer::new(config).sanitize(input)
}

#[rstest]
#[case::row_1("head", "<div style=\"width: 100px\">Hello world</div>", "")]
fn testSanitizeForHead(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new().allow_element("div", []);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "textarea",
    "<div style=\"width: 100px\">Hello</div> world",
    "&lt;div style&#61;&#34;width: 100px&#34;&gt;Hello&lt;/div&gt; world"
)]
fn testSanitizeForTextarea(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new().allow_element("div", []);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "title",
    "<div style=\"width: 100px\">Hello</div> world",
    "&lt;div style&#61;&#34;width: 100px&#34;&gt;Hello&lt;/div&gt; world"
)]
fn testSanitizeForTitle(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new().allow_element("div", []);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<div style=\"width: 100px\">Hello</div> world",
    "<div>Hello</div> world"
)]
#[case::row_2("body", "<span style=\"width: 100px\">Hello</span> world", " world")]
fn testAllowElement(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new().allow_element("div", []);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<div style=\"width: 100px\">Hello</div> world",
    "<div style=\"width: 100px\">Hello</div> world"
)]
#[case::row_2("body", "<span style=\"width: 100px\">Hello</span> world", " world")]
fn testAllowElementWithAttribute(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new().allow_element("div", ["style"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1("body", "<div style=\"width: 100px\">Hello</div> world", "Hello world")]
#[case::row_2("body", "<span style=\"width: 100px\">Hello</span> world", " world")]
fn testBlockElement(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new().block_element("div");
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1("body", "<div style=\"width: 100px\">Hello</div> world", " world")]
#[case::row_2("body", "<span style=\"width: 100px\">Hello</span> world", " world")]
fn testDropElement(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .block_element("div")
        .drop_element("div");
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<div style=\"width: 100px\">Hello</div> world",
    "<div style=\"width: 100px\">Hello</div> world"
)]
#[case::row_2(
    "body",
    "<span style=\"width: 100px\">Hello</span> world",
    "<span>Hello</span> world"
)]
fn testAllowAttributeOnElement(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("span", [])
        .allow_attribute("style", ["div"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<div style=\"width: 100px\">Hello</div> world",
    "<div style=\"width: 100px\">Hello</div> world"
)]
#[case::row_2(
    "body",
    "<span style=\"width: 100px\">Hello</span> world",
    "<span style=\"width: 100px\">Hello</span> world"
)]
fn testAllowAttributeEverywhere(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("span", [])
        .allow_attribute("style", "*");
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<div style=\"width: 100px\">Hello</div> world",
    "<div style=\"width: 100px\">Hello</div> world"
)]
#[case::row_2(
    "body",
    "<span style=\"width: 100px\">Hello</span> world",
    "<span>Hello</span> world"
)]
fn testDropAttributeOnElement(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("span", [])
        .allow_attribute("style", "*")
        .drop_attribute("style", "span");
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<div style=\"width: 100px\">Hello</div> world",
    "<div>Hello</div> world"
)]
#[case::row_2(
    "body",
    "<span style=\"width: 100px\">Hello</span> world",
    "<span>Hello</span> world"
)]
fn testDropAttributeEverywhere(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("span", [])
        .allow_attribute("style", "*")
        .drop_attribute("style", "*");
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<img title=\"My image\" src=\"https://example.com/image.png\" loading=\"eager\" onerror=\"alert('1234')\" />",
    "<img title=\"My image\" src=\"https://example.com/image.png\" loading=\"lazy\" />"
)]
#[case::row_2(
    "body",
    "<a>Hello</a> world",
    "<a rel=\"noopener noreferrer\">Hello</a> world"
)]
#[case::row_3(
    "body",
    "<a href=\"https://symfony.com\">Hello</a> world",
    "<a href=\"https://symfony.com\" rel=\"noopener noreferrer\">Hello</a> world"
)]
#[case::row_4(
    "body",
    "<div style=\"width: 100px\">Hello</div> world",
    "<div>Hello</div> world"
)]
#[case::row_5(
    "body",
    "<a href=\"https://symfony.com\" rel=\"noopener\">Hello</a> world",
    "<a href=\"https://symfony.com\" rel=\"noopener noreferrer\">Hello</a> world"
)]
fn testForceAttribute(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", [])
        .allow_element("img", "*")
        .allow_element("a", ["href"])
        .force_attribute("a", "rel", "noopener noreferrer")
        .force_attribute("img", "loading", "lazy");
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<a href=\"http://symfony.com\">Hello world</a>",
    "<a href=\"https://symfony.com\">Hello world</a>"
)]
#[case::row_2(
    "body",
    "<a href=\"https://symfony.com\">Hello world</a>",
    "<a href=\"https://symfony.com\">Hello world</a>"
)]
#[case::row_3("body", "<a href=\"/index.php\">Hello world</a>", "<a>Hello world</a>")]
fn testForceHttps(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("a", ["href"])
        .force_https_urls(true);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<a href=\"https://trusted.com\">Hello world</a>",
    "<a href=\"https://trusted.com\">Hello world</a>"
)]
#[case::row_2(
    "body",
    "<a href=\"mailto:galopintitouan@gmail.com\">Hello world</a>",
    "<a>Hello world</a>"
)]
fn testAllowLinksSchemes(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("a", ["href"])
        .allow_link_schemes(&["https"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<a href=\"https://trusted.com\">Hello world</a>",
    "<a href=\"https://trusted.com\">Hello world</a>"
)]
#[case::row_2(
    "body",
    "<a href=\"https://untrusted.com\">Hello world</a>",
    "<a>Hello world</a>"
)]
fn testAllowLinksHosts(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("a", ["href"])
        .allow_link_hosts(Some(&["trusted.com"]));
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<area href=\"https://trusted.com\">",
    "<area href=\"https://trusted.com\" />"
)]
#[case::row_2("body", "<area href=\"https://untrusted.com\">", "<area />")]
fn testAreaUsesLinkPolicy(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("area", ["href"])
        .allow_link_hosts(Some(&["trusted.com"]));
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<a href=\"/index.php\">Hello world</a>",
    "<a href=\"/index.php\">Hello world</a>"
)]
#[case::row_2(
    "body",
    "<a href=\"https://symfony.com\">Hello world</a>",
    "<a href=\"https://symfony.com\">Hello world</a>"
)]
fn testAllowLinksRelative(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("a", ["href"])
        .allow_relative_links(true);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<img src=\"https://trusted.com\" />",
    "<img src=\"https://trusted.com\" />"
)]
#[case::row_2("body", "<img src=\"http://trusted.com\" />", "<img />")]
#[case::row_3("body", "<img src=\"/image.png\" />", "<img />")]
fn testAllowMediaSchemes(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["src"])
        .allow_media_schemes(&["https"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<img src=\"https://trusted.com\" />",
    "<img src=\"https://trusted.com\" />"
)]
#[case::row_2("body", "<img src=\"https://untrusted.com\" />", "<img />")]
#[case::row_3("body", "<img src=\"/image.png\" />", "<img />")]
fn testAllowMediasHosts(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["src"])
        .allow_media_hosts(Some(&["trusted.com"]));
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1("body", "<img src=\"/image.png\" />", "<img src=\"/image.png\" />")]
#[case::row_2(
    "body",
    "<img src=\"https://trusted.com\" />",
    "<img src=\"https://trusted.com\" />"
)]
fn testAllowMediasRelative(#[case] context: &str, #[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["src"])
        .allow_relative_medias(true);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<form action=\"javascript:alert(1)\">Hello world</form>",
    "<form>Hello world</form>"
)]
#[case::row_2(
    "body",
    "<form action=\"data:text/html,foo\">Hello world</form>",
    "<form>Hello world</form>"
)]
#[case::row_3(
    "body",
    "<form action=\"https://symfony.com\">Hello world</form>",
    "<form action=\"https://symfony.com\">Hello world</form>"
)]
fn testActionAttributeIsSanitized(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new().allow_element("form", ["action"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<button formaction=\"javascript:alert(1)\">Submit</button>",
    "<button>Submit</button>"
)]
#[case::row_2(
    "body",
    "<input type=\"image\" formaction=\"javascript:alert(1)\">",
    "<input type=\"image\" />"
)]
#[case::row_3(
    "body",
    "<button formaction=\"https://symfony.com\">Submit</button>",
    "<button formaction=\"https://symfony.com\">Submit</button>"
)]
fn testFormactionAttributeIsSanitized(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("button", ["formaction"])
        .allow_element("input", ["type", "formaction"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<video poster=\"javascript:alert(1)\">Hello world</video>",
    "<video>Hello world</video>"
)]
#[case::row_2(
    "body",
    "<video poster=\"https://symfony.com/poster.jpg\">Hello world</video>",
    "<video poster=\"https://symfony.com/poster.jpg\">Hello world</video>"
)]
fn testPosterAttributeIsSanitized(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new().allow_element("video", ["poster"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<blockquote cite=\"javascript:alert(1)\">Hello world</blockquote>",
    "<blockquote>Hello world</blockquote>"
)]
#[case::row_2(
    "body",
    "<q cite=\"https://symfony.com\">Hello world</q>",
    "<q cite=\"https://symfony.com\">Hello world</q>"
)]
fn testCiteAttributeIsSanitized(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("blockquote", ["cite"])
        .allow_element("q", ["cite"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "head",
    "<meta http-equiv=\"refresh\" content=\"0; url=javascript:alert(1)\">",
    "<meta http-equiv=\"refresh\" />"
)]
#[case::row_2(
    "head",
    "<meta http-equiv=\"refresh\" content=\"5; url=https://symfony.com/\">",
    "<meta http-equiv=\"refresh\" content=\"5; url&#61;https://symfony.com/\" />"
)]
#[case::row_3(
    "head",
    "<meta http-equiv=\"refresh\" content=\"5\">",
    "<meta http-equiv=\"refresh\" content=\"5\" />"
)]
fn testMetaRefreshContentIsSanitized(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new().allow_element("meta", ["http-equiv", "content"]);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<div data-attr=\"old value\">Hello world</div>",
    "<div data-attr=\"new value\">Hello world</div>"
)]
fn testCustomAttributeSanitizer(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", ["data-attr"])
        .with_attribute_sanitizer(Arc::new(NewValueSanitizer));
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[rstest]
#[case::row_1(
    "body",
    "<div data-foo=\"abc\" data-bar=\"xyz\">Hello world</div>",
    "<div data-foo=\"cba\" data-bar=\"zyx\">Hello world</div>"
)]
fn testWildcardAttributeSanitizerIsCalled(
    #[case] context: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("div", ["data-foo", "data-bar"])
        .with_attribute_sanitizer(Arc::new(ReverseSanitizer));
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[test]
fn testSanitizeDeepNestedString() {
    let config = HtmlSanitizerConfig::new().allow_element("div", []);
    assert_ne!("", sanitize(config, &"<div>T".repeat(10000)));
}

#[rstest]
#[case::raw_null("Null byte\0")]
#[case::null_reference("Null byte&#0;")]
fn testSanitizeNullByte(#[case] input: &str) {
    assert_eq!(
        "Null byte\u{FFFD}",
        sanitize(HtmlSanitizerConfig::new(), input)
    );
}

#[test]
fn testSanitizeDefaultBody() {
    let config = HtmlSanitizerConfig::new().allow_element("div", []);
    assert_eq!(
        "<div>Hello</div> world",
        HtmlSanitizer::new(config).sanitize(r#"<div style="width: 100px">Hello</div> world"#)
    );
}

#[rstest]
#[case::object_data_javascript(
    "object",
    "data",
    r#"<object data="javascript:alert(1)">x</object>"#,
    "<object>x</object>"
)]
#[case::object_data_http_kept(
    "object",
    "data",
    r#"<object data="https://symfony.com/x">x</object>"#,
    r#"<object data="https://symfony.com/x">x</object>"#
)]
#[case::applet_codebase_javascript(
    "applet",
    "codebase",
    r#"<applet codebase="javascript:alert(1)">x</applet>"#,
    "<applet>x</applet>"
)]
#[case::applet_archive_javascript(
    "applet",
    "archive",
    r#"<applet archive="javascript:alert(1)">x</applet>"#,
    "<applet>x</applet>"
)]
#[case::object_codebase_javascript(
    "object",
    "codebase",
    r#"<object codebase="javascript:alert(1)">x</object>"#,
    "<object>x</object>"
)]
#[case::iframe_longdesc_javascript(
    "iframe",
    "longdesc",
    r#"<iframe longdesc="javascript:alert(1)">x</iframe>"#,
    "<iframe>x</iframe>"
)]
#[case::img_longdesc_javascript(
    "img",
    "longdesc",
    r#"<img longdesc="javascript:alert(1)">"#,
    "<img />"
)]
fn testUrlAttributesAreSanitizedAcrossEmbeddingElements(
    #[case] element: &str,
    #[case] attribute: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new().allow_element(element, [attribute]);
    assert_eq!(expected, sanitize(config, input));
}

#[rstest]
#[case::textarea("textarea")]
#[case::title("title")]
fn testMaxInputLengthIsAppliedToTextContext(
    #[case] context: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = HtmlSanitizerConfig::new();
    let max = usize::try_from(config.get_max_input_length())?;
    let input = "A".repeat(max + 100);
    let expected = "A".repeat(max);
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, &input)
    );
    Ok(())
}

#[rstest]
#[case::colon(":", "<a>Hello world</a>")]
#[case::double_colon("::", "<a>Hello world</a>")]
#[case::colon_link(":link.php", "<a>Hello world</a>")]
#[case::dot_slash_colon("./:link.php", r#"<a href="./:link.php">Hello world</a>"#)]
fn testAllowRelativeLinksRejectsColonInFirstPathSegment(
    #[case] href: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("a", ["href"])
        .allow_relative_links(true);
    assert_eq!(
        expected,
        sanitize(config, &format!(r#"<a href="{href}">Hello world</a>"#))
    );
}

#[rstest]
#[case::stylesheet(r#"<link rel="stylesheet" href="https://evil.example/x.css">"#, "")]
#[case::data_stylesheet(r#"<link rel="stylesheet" href="data:text/css,body{background:url(https://evil.example/leak)}">"#, "")]
#[case::import(r#"<link rel="import" href="https://evil.example/x.html">"#, "")]
#[case::referrer_policy(r#"<meta name="referrer" content="unsafe-url">"#, "")]
#[case::title("<title>Hello</title>", "<title>Hello</title>")]
fn testSanitizeForHeadWithSafeElements(#[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for("head", input)
    );
}

#[test]
fn testSanitizeWithSafeElementsDropsReferrerPolicy() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        r#"<a href="https://evil.example/">Hello</a><img src="https://evil.example/pixel" />"#,
        sanitize(
            config,
            r#"<a href="https://evil.example/" referrerpolicy="unsafe-url">Hello</a><img src="https://evil.example/pixel" referrerpolicy="unsafe-url">"#
        )
    );
}

#[test]
fn testSanitizeWithSafeElementsDropsPlaintext() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        "Hello",
        sanitize(config, "Hello<plaintext>the rest of the page")
    );
}

#[test]
fn testSanitizeWithSafeElementsBlocksHtmlAndBody() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        "<p>Hello</p>",
        sanitize(config.clone(), "<body inert><p>Hello</p></body>")
    );
    assert_eq!(
        "<p>Hello</p>",
        sanitize(config.clone(), r#"<html dir="rtl"><p>Hello</p></html>"#)
    );
    assert_eq!(
        "<div>Hello</div>",
        sanitize(config.clone(), "<div><body inert>Hello</body></div>")
    );
    let document = r#"<html dir="rtl"><head><title>Hello</title></head><body inert><p>world</p></body></html>"#;
    assert_eq!("<p>world</p>", sanitize(config.clone(), document));
    assert_eq!(
        "<p>world</p>",
        HtmlSanitizer::new(config).sanitize_for("html", document)
    );
}

#[test]
fn testSanitizeWithSafeElementsDropsTheOpenerLinkType() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        r#"<a href="https://example.com/" target="_blank">Hello</a>"#,
        sanitize(
            config.clone(),
            r#"<a href="https://example.com/" target="_blank" rel="opener">Hello</a>"#
        )
    );
    assert_eq!(
        r#"<a href="https://example.com/" target="_blank" rel="nofollow noreferrer">Hello</a>"#,
        sanitize(
            config.clone(),
            r#"<a href="https://example.com/" target="_blank" rel="nofollow OPENER noreferrer">Hello</a>"#
        )
    );
    assert_eq!(
        r#"<area href="https://example.com/" target="_blank" />"#,
        sanitize(
            config,
            r#"<area href="https://example.com/" target="_blank" rel="opener">"#
        )
    );
}

#[test]
fn testSanitizeWithSafeElementsTurnsNamedTargetsIntoBlank() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    for target in ["foo", "_new", " _blank"] {
        assert_eq!(
            r#"<a href="https://example.com/" target="_blank">Hello</a>"#,
            sanitize(
                config.clone(),
                &format!(r#"<a href="https://example.com/" target="{target}">Hello</a>"#)
            )
        );
    }
    for target in ["_blank", "_BLANK", "_self", "_parent", "_top"] {
        let link =
            format!(r#"<a href="https://example.com/" target="{target}" rel="noopener">Hello</a>"#);
        assert_eq!(link, sanitize(config.clone(), &link));
    }
}

#[rstest]
#[case::named_target_of_a_form(
    r#"<form action="https://example.com/" target="checkout"><button>Pay</button></form>"#,
    r#"<form action="https://example.com/" target="_blank"><button>Pay</button></form>"#
)]
#[case::opener_link_type_of_a_form(r#"<form action="https://example.com/" target="_blank" rel="nofollow OPENER noreferrer"><button>Pay</button></form>"#, r#"<form action="https://example.com/" target="_blank" rel="nofollow noreferrer"><button>Pay</button></form>"#)]
#[case::only_the_opener_link_type_of_a_form(r#"<form action="https://example.com/" target="_blank" rel="opener"><button>Pay</button></form>"#, r#"<form action="https://example.com/" target="_blank"><button>Pay</button></form>"#)]
#[case::named_formtarget_of_a_button(
    r#"<form action="https://example.com/"><button formtarget="_new">Pay</button></form>"#,
    r#"<form action="https://example.com/"><button formtarget="_blank">Pay</button></form>"#
)]
#[case::named_formtarget_of_an_input(
    r#"<form action="https://example.com/"><input type="submit" formtarget=" _blank" /></form>"#,
    r#"<form action="https://example.com/"><input type="submit" formtarget="_blank" /></form>"#
)]
#[case::keywords(r#"<form action="https://example.com/" target="_top" rel="noopener"><button formtarget="_SELF">Pay</button><input type="image" formtarget="_parent" /></form>"#, r#"<form action="https://example.com/" target="_top" rel="noopener"><button formtarget="_SELF">Pay</button><input type="image" formtarget="_parent" /></form>"#)]
fn testSanitizeWithStaticElementsTurnsNamedFormTargetsIntoBlankAndDropsTheOpenerLinkType(
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new().allow_static_elements();
    assert_eq!(expected, HtmlSanitizer::new(config).sanitize(input));
}

#[test]
fn testSanitizeTurnsTheNamedTargetOfBaseIntoBlank() {
    let config = HtmlSanitizerConfig::new()
        .allow_safe_elements()
        .allow_element("base", ["target"]);
    assert_eq!(
        r#"<base target="_blank" /><a href="https://example.com/">Pay</a>"#,
        sanitize(
            config,
            r#"<base target="checkout" /><a href="https://example.com/">Pay</a>"#
        )
    );
}

#[test]
fn testSanitizeWithSafeElementsDropsAttributesThatActOnThePage() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        r#"<img src="https://example.com/x.png" />"#,
        sanitize(
            config.clone(),
            r#"<img name="cookie" src="https://example.com/x.png">"#
        )
    );
    assert_eq!(
        "<details open><summary>Hello</summary>world</details>",
        sanitize(
            config.clone(),
            r#"<details name="faq" open><summary>Hello</summary>world</details>"#
        )
    );
    assert_eq!(
        "<label>Hello</label>",
        sanitize(
            config.clone(),
            r#"<label for="delete-account">Hello</label>"#
        )
    );
    assert_eq!(
        "<p>Hello</p>",
        sanitize(config.clone(), r#"<p is="page-widget">Hello</p>"#)
    );
    assert_eq!(
        "<span>Hello</span>",
        sanitize(config.clone(), r#"<span slot="header">Hello</span>"#)
    );
    assert_eq!(
        r#"<a href="https://example.com/">Hello</a>"#,
        sanitize(
            config,
            r#"<a href="https://example.com/" accesskey="s" tabindex="1" download="invoice.pdf">Hello</a>"#
        )
    );
}

#[test]
fn testSanitizeWithSafeElementsDropsElementsThatActOnThePage() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        "Hello",
        sanitize(
            config.clone(),
            r#"Hello<button type="reset">world</button>"#
        )
    );
    assert_eq!(
        "Hello",
        sanitize(config.clone(), "Hello<dialog open>world</dialog>")
    );
    assert_eq!(
        "Hello",
        sanitize(
            config,
            r#"Hello<datalist id="emails"><option>world</option></datalist>"#
        )
    );
}

#[test]
fn testSanitizeWithSafeElementsKeepsIds() {
    let config = HtmlSanitizerConfig::new()
        .allow_safe_elements()
        .allow_relative_links(true);
    assert_eq!(
        r##"<a href="#intro">Hello</a><h2 id="intro">world</h2>"##,
        sanitize(
            config,
            r##"<a href="#intro">Hello</a><h2 id="intro">world</h2>"##
        )
    );
}

#[test]
fn testSanitizeWithSafeElementsKeepsImageMapNames() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        r##"<img src="https://example.com/x.png" usemap="#m" /><map name="m"><area href="https://example.com/" alt="Example" shape="rect" coords="0,0,10,10" /></map>"##,
        sanitize(
            config.clone(),
            r##"<img src="https://example.com/x.png" usemap="#m"><map name="m"><area href="https://example.com/" alt="Example" shape="rect" coords="0,0,10,10"></map>"##
        )
    );
    assert_eq!(
        r#"<img src="https://example.com/x.png" /><a href="https://example.com/">Hello</a>"#,
        sanitize(
            config,
            r#"<img name="m" src="https://example.com/x.png"><a name="m" href="https://example.com/">Hello</a>"#
        )
    );
}

#[test]
fn testSanitizeDeeplyNestedHtml() -> Result<(), Box<dyn std::error::Error>> {
    let config = HtmlSanitizerConfig::new()
        .block_element("span")
        .with_max_input_length(-1)?;
    assert_eq!(
        "Lorem",
        sanitize(config, &format!("{}Lorem", "<span>".repeat(40_000)))
    );
    Ok(())
}

#[test]
fn testSanitizeKeepsNestedSvgAndMathMlElements() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("p", [])
        .allow_element("svg", [])
        .allow_element("circle", [])
        .allow_element("math", [])
        .allow_element("mi", []);
    assert_eq!(
        "<p><svg><circle></circle></svg><math><mi>x</mi></math></p>",
        sanitize(
            config,
            "<p><svg><circle></circle></svg><math><mi>x</mi></math></p>"
        )
    );
}

#[test]
fn testSanitizeUnclosedFormattingElements() {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    let formatting: Vec<String> = (0..400).map(|i| format!("<b id={i}>")).collect();
    let formatting = formatting.concat();
    let input = format!("<p>{formatting}{}", "<p>x".repeat(1000));
    let sanitizer = HtmlSanitizer::new(config);
    assert!(sanitizer.sanitize(&input).len() < 2 * input.len());
    assert!(sanitizer.sanitize_for("td", &input).len() < 2 * input.len());
}

#[test]
fn testAllowLinksRelativeDoesNotAllowSchemeRelativeHosts() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("a", ["href"])
        .allow_link_hosts(Some(&["trusted.com"]))
        .allow_relative_links(true);
    for href in [
        "https:untrusted.com",
        "https:untrusted.com/login",
        "http:untrusted.com",
        "https:/untrusted.com",
        "https:///untrusted.com",
        "///untrusted.com",
        "//untrusted.com",
        "https://://untrusted.com/",
        "https://:/untrusted.com/",
        "//:/untrusted.com/",
    ] {
        assert_eq!(
            "<a>Hello world</a>",
            sanitize(
                config.clone(),
                &format!(r#"<a href="{href}">Hello world</a>"#)
            )
        );
    }
    assert_eq!(
        r#"<a href="/index.php">Hello world</a>"#,
        sanitize(config.clone(), r#"<a href="/index.php">Hello world</a>"#)
    );
    assert_eq!(
        r#"<a href="https://trusted.com/index.php">Hello world</a>"#,
        sanitize(
            config,
            r#"<a href="https://trusted.com/index.php">Hello world</a>"#
        )
    );
}

#[rstest]
#[case::iframe(
    "body",
    "iframe",
    "src",
    r#"<iframe src="data:text/html,&lt;script&gt;alert(1)&lt;/script&gt;"></iframe>"#,
    "<iframe></iframe>"
)]
#[case::iframe_with_an_upper_case_scheme(
    "body",
    "iframe",
    "src",
    r#"<iframe src="DATA:text/html,x"></iframe>"#,
    "<iframe></iframe>"
)]
#[case::embed(
    "body",
    "embed",
    "src",
    r#"<embed src="data:text/html;base64,eA==">"#,
    "<embed />"
)]
#[case::object(
    "body",
    "object",
    "data",
    r#"<object data="data:text/html,x"></object>"#,
    "<object></object>"
)]
#[case::portal(
    "body",
    "portal",
    "src",
    r#"<portal src="data:text/html,x"></portal>"#,
    "<portal></portal>"
)]
#[case::link(
    "head",
    "link",
    "href",
    r#"<link href="data:text/css,a{}">"#,
    "<link />"
)]
#[case::iframe_from_an_allowed_host(
    "body",
    "iframe",
    "src",
    r#"<iframe src="https://trusted.com/embed"></iframe>"#,
    r#"<iframe src="https://trusted.com/embed"></iframe>"#
)]
#[case::image(
    "body",
    "img",
    "src",
    r#"<img src="data:image/png;base64,eA==">"#,
    r#"<img src="data:image/png;base64,eA&#61;&#61;" />"#
)]
fn testAllowMediasHostsWithDataUrls(
    #[case] context: &str,
    #[case] element: &str,
    #[case] attribute: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let config = HtmlSanitizerConfig::new()
        .allow_element(element, [attribute])
        .allow_media_hosts(Some(&["trusted.com"]));
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(context, input)
    );
}

#[test]
fn testDataUrlsInIframesWithoutAllowedMediaHosts() {
    let config = HtmlSanitizerConfig::new().allow_element("iframe", ["src"]);
    assert_eq!(
        r#"<iframe src="data:text/html,x"></iframe>"#,
        sanitize(config, r#"<iframe src="data:text/html,x"></iframe>"#)
    );
}

#[test]
fn testAllowMediasRelativeDoesNotAllowSchemeRelativeHosts() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["src"])
        .allow_media_hosts(Some(&["trusted.com"]))
        .allow_relative_medias(true);
    for src in [
        "https:untrusted.com/image.png",
        "https:/untrusted.com/image.png",
        "https:///untrusted.com/image.png",
        "///untrusted.com/image.png",
        "//untrusted.com/image.png",
        "https://://untrusted.com/image.png",
        "//:/untrusted.com/image.png",
    ] {
        assert_eq!(
            "<img />",
            sanitize(config.clone(), &format!(r#"<img src="{src}" />"#))
        );
    }
    assert_eq!(
        r#"<img src="/image.png" />"#,
        sanitize(config.clone(), r#"<img src="/image.png" />"#)
    );
    assert_eq!(
        r#"<img src="//trusted.com/image.png" />"#,
        sanitize(config, r#"<img src="//trusted.com/image.png" />"#)
    );
}

#[test]
fn testAllowedHostsApplyToHostZero() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("a", ["href"])
        .allow_element("img", ["src"])
        .allow_link_hosts(Some(&["trusted.com"]))
        .allow_relative_links(true)
        .allow_media_hosts(Some(&["trusted.com"]))
        .allow_relative_medias(true);
    assert_eq!(
        "<a>Hello world</a>",
        sanitize(config.clone(), r#"<a href="https://0/">Hello world</a>"#)
    );
    assert_eq!(
        "<a>Hello world</a>",
        sanitize(config.clone(), r#"<a href="//0/login">Hello world</a>"#)
    );
    assert_eq!(
        "<img />",
        sanitize(config, r#"<img src="https://0/image.png" />"#)
    );
}

#[test]
fn testAllowMediasHostsInSrcset() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["src", "srcset"])
        .allow_media_hosts(Some(&["trusted.com"]));
    assert_eq!(
        r#"<img srcset="https://trusted.com/b.png 2x" />"#,
        sanitize(
            config.clone(),
            r#"<img srcset="https://untrusted.com/a.png 1x, https://trusted.com/b.png 2x" />"#
        )
    );
    assert_eq!(
        "<img />",
        sanitize(
            config.clone(),
            r#"<img srcset="https://untrusted.com/a.png 1x" />"#
        )
    );
    assert_eq!(
        "<img />",
        sanitize(config, r#"<img src="https://untrusted.com/a.png" />"#)
    );
}

#[test]
fn testAllowMediasSchemesInSrcset() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("picture", [])
        .allow_element("source", ["srcset"])
        .allow_element("img", ["src"])
        .allow_media_schemes(&["https"]);
    assert_eq!(
        "<picture><source /><img /></picture>",
        sanitize(
            config.clone(),
            r#"<picture><source srcset="http://trusted.com/a.png 1x"><img src="http://trusted.com/a.png"></picture>"#
        )
    );
    assert_eq!(
        r#"<picture><source srcset="https://trusted.com/a.png 1x" /></picture>"#,
        sanitize(
            config,
            r#"<picture><source srcset="https://trusted.com/a.png 1x, ftp://trusted.com/b.png 2x"></picture>"#
        )
    );
}

#[test]
fn testAllowMediasHostsInImageSrcset() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("link", ["rel", "as", "href", "imagesrcset"])
        .allow_media_hosts(Some(&["trusted.com"]))
        .allow_link_hosts(Some(&["trusted.com"]));
    assert_eq!(r#"<link rel="preload" as="image" imagesrcset="https://trusted.com/b.png 2x" href="https://trusted.com/fallback.png" />"#, HtmlSanitizer::new(config.clone()).sanitize_for("head", r#"<link rel="preload" as="image" imagesrcset="https://untrusted.com/a.png 1x, https://trusted.com/b.png 2x" href="https://trusted.com/fallback.png">"#));
    assert_eq!(r#"<link rel="preload" as="image" href="https://trusted.com/fallback.png" />"#, HtmlSanitizer::new(config).sanitize_for("head", r#"<link rel="preload" as="image" imagesrcset="https://untrusted.com/a.png 1x" href="https://trusted.com/fallback.png">"#));
}

#[test]
fn testAllowedSrcsetIsPreservedWithItsDescriptors() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["src", "srcset"])
        .allow_media_hosts(Some(&["trusted.com"]));
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png 1x, https://trusted.com/b.png 2x, https://trusted.com/c.png 640w, https://trusted.com/d.png" />"#,
        sanitize(
            config,
            r#"<img srcset="https://trusted.com/a.png 1x, https://trusted.com/b.png 2x, https://trusted.com/c.png 640w, https://trusted.com/d.png" />"#
        )
    );
}

#[test]
fn testSrcsetCommasInsideUrlsAreNotCandidateSeparators() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["srcset"])
        .allow_media_hosts(Some(&["trusted.com"]));
    assert_eq!(
        r#"<img srcset="https://trusted.com/a,b.png 1x, https://trusted.com/c,d.png 2x" />"#,
        sanitize(
            config.clone(),
            r#"<img srcset="https://trusted.com/a,b.png 1x,https://trusted.com/c,d.png 2x" />"#
        )
    );
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png, https://trusted.com/b.png 2x" />"#,
        sanitize(
            config,
            r#"<img srcset="https://trusted.com/a.png,,, https://trusted.com/b.png 2x" />"#
        )
    );
}

#[test]
fn testSrcsetCommasInsideDescriptorParenthesesAreNotCandidateSeparators() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["srcset"])
        .allow_media_hosts(Some(&["trusted.com"]));
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png (a,b)" />"#,
        sanitize(
            config.clone(),
            r#"<img srcset="https://trusted.com/a.png (a,b) , https://evil.com/x.png 1x" />"#
        )
    );
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png (a,b), https://trusted.com/c.png 1x" />"#,
        sanitize(
            config.clone(),
            r#"<img srcset="https://trusted.com/a.png (a,b), https://trusted.com/c.png 1x" />"#
        )
    );
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png 1x" />"#,
        sanitize(
            config.clone(),
            r#"<img srcset="https://evil.com/x.png (a,b) , https://trusted.com/a.png 1x" />"#
        )
    );
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png (a,b" />"#,
        sanitize(
            config.clone(),
            r#"<img srcset="https://trusted.com/a.png (a,b" />"#
        )
    );
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png (a(b)" />"#,
        sanitize(
            config,
            r#"<img srcset="https://trusted.com/a.png (a(b),c) 2x, https://evil.com/x.png 1x" />"#
        )
    );
}

/// The configuration of `provideSrcsetCandidatesWhoseUrlIsRebuiltWithATrailingComma()`.
fn srcset() -> HtmlSanitizerConfig {
    HtmlSanitizerConfig::new().allow_element("img", ["srcset"])
}

#[rstest]
#[case::empty_port(
    srcset(),
    r#"<img srcset="https://trusted.com,: /a.png 2x" />"#,
    "<img />"
)]
#[case::empty_port_before_a_valid_candidate(
    srcset(),
    r#"<img srcset="https://trusted.com,: /a.png 2x, https://trusted.com/b.png 1x" />"#,
    r#"<img srcset="https://trusted.com/b.png 1x" />"#
)]
#[case::empty_port_in_a_nested_url(srcset().allow_media_schemes(&["https", "view-source"]), r#"<img srcset="view-source:https://trusted.com,: /a.png 2x" />"#, "<img />")]
#[case::empty_port_without_descriptors(
    srcset(),
    r#"<img srcset="https://trusted.com,:, https://trusted.com/b.png 1x" />"#,
    r#"<img srcset="https://trusted.com/b.png 1x" />"#
)]
#[case::hostless_scheme_with_a_host_list(srcset().allow_media_hosts(Some(&["trusted.com"])), r#"<img srcset="data://x,: https://evil.com/x.png 2x" />"#, "<img />")]
#[case::descriptors_in_parentheses(srcset().allow_media_hosts(Some(&["trusted.com"])), r#"<img srcset="data://x,: (a, https://evil.com/x.png 1x, https://evil.com/y.png 2x" />"#, "<img />")]
fn testSrcsetCandidateWhoseUrlIsRebuiltWithATrailingCommaIsDropped(
    #[case] config: HtmlSanitizerConfig,
    #[case] input: &str,
    #[case] expected: &str,
) {
    assert_eq!(expected, HtmlSanitizer::new(config).sanitize(input));
}

#[test]
fn testSrcsetDescriptorWhitespaceIsNormalized() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["srcset"])
        .allow_media_hosts(Some(&["trusted.com"]));
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png 100w 2x, https://trusted.com/b.png 1x" />"#,
        sanitize(
            config,
            "<img srcset=\"https://trusted.com/a.png \t 100w\n\n2x ,\t https://trusted.com/b.png   1x\" />"
        )
    );
}

#[test]
fn testForceHttpsUrlsInSrcset() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["srcset"])
        .force_https_urls(true);
    assert_eq!(
        r#"<img srcset="https://trusted.com/a.png 1x" />"#,
        sanitize(config, r#"<img srcset="http://trusted.com/a.png 1x" />"#)
    );
}

#[test]
fn testAllowRelativeMediasInSrcset() {
    let config = HtmlSanitizerConfig::new().allow_element("img", ["srcset"]);
    assert_eq!(
        "<img />",
        sanitize(config.clone(), r#"<img srcset="/a.png 1x" />"#)
    );
    assert_eq!(
        r#"<img srcset="/a.png 1x" />"#,
        sanitize(
            config.allow_relative_medias(true),
            r#"<img srcset="/a.png 1x" />"#
        )
    );
}

#[test]
fn testAllowRelativeMediasInSrcsetDoesNotAllowSchemeRelativeHosts() {
    let config = HtmlSanitizerConfig::new()
        .allow_element("img", ["srcset"])
        .allow_media_hosts(Some(&["trusted.com"]))
        .allow_relative_medias(true);
    assert_eq!(
        r#"<img srcset="/b.png 2x" />"#,
        sanitize(
            config.clone(),
            r#"<img srcset="https:untrusted.com/a.png 1x, /b.png 2x" />"#
        )
    );
    assert_eq!(
        r#"<img srcset="https://trusted.com/c.png 3x" />"#,
        sanitize(
            config.clone(),
            r#"<img srcset="https:/untrusted.com/a.png 1x, ///untrusted.com/b.png 2x, https://trusted.com/c.png 3x" />"#
        )
    );
    assert_eq!(
        "<img />",
        sanitize(config, r#"<img srcset="https:untrusted.com/a.png 1x" />"#)
    );
}

#[rstest]
#[case::set(
    r#"<svg><a><set attributeName="href" to="javascript:alert(1)"/><circle r="5"/></a></svg>"#,
    r#"<svg><a><set to="javascript:alert(1)"></set><circle r="5"></circle></a></svg>"#
)]
#[case::animate_with_values(r#"<svg><a><animate attributeName="href" values="javascript:alert(1)" dur="1s"/><circle r="5"/></a></svg>"#, r#"<svg><a><animate values="javascript:alert(1)" dur="1s"></animate><circle r="5"></circle></a></svg>"#)]
#[case::animate_with_from_and_to(r#"<svg><a><animate attributeName="href" from="javascript:alert(1)" to="javascript:alert(2)" dur="1s"/><circle r="5"/></a></svg>"#, r#"<svg><a><animate from="javascript:alert(1)" to="javascript:alert(2)" dur="1s"></animate><circle r="5"></circle></a></svg>"#)]
#[case::link_of_another_element(r##"<svg><a id="link"><circle r="5"/></a><set href="#link" attributeName="href" to="javascript:alert(1)"/></svg>"##, r##"<svg><a id="link"><circle r="5"></circle></a><set href="#link" to="javascript:alert(1)"></set></svg>"##)]
#[case::xlink_href(r#"<svg><a><set attributeName="xlink:href" to="javascript:alert(1)"/><circle r="5"/></a></svg>"#, r#"<svg><a><set to="javascript:alert(1)"></set><circle r="5"></circle></a></svg>"#)]
#[case::character_references(r#"<svg><a><set attributeName="&#104;&#x72;ef" to="javascript:alert(1)"/><circle r="5"/></a></svg>"#, r#"<svg><a><set to="javascript:alert(1)"></set><circle r="5"></circle></a></svg>"#)]
#[case::case_and_white_space(
    r#"<svg><a><set attributeName=" HREF " to="javascript:alert(1)"/><circle r="5"/></a></svg>"#,
    r#"<svg><a><set to="javascript:alert(1)"></set><circle r="5"></circle></a></svg>"#
)]
#[case::another_attribute(r#"<svg><circle r="5"><animate attributeName="r" values="5;9" dur="1s"/></circle></svg>"#, r#"<svg><circle r="5"><animate attributename="r" values="5;9" dur="1s"></animate></circle></svg>"#)]
fn testSvgAnimationsCannotSetLinks(#[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("svg", [])
        .allow_element("a", ["href", "id"])
        .allow_element("circle", ["r"])
        .allow_element("set", ["attributename", "to", "href"])
        .allow_element("animate", ["attributename", "values", "from", "to", "dur"])
        .allow_relative_medias(true);
    assert_eq!(expected, HtmlSanitizer::new(config).sanitize(input));
}

#[rstest]
#[case::javascript_link(
    r#"<svg><a xlink:href="javascript:alert(1)"><text y="20">x</text></a></svg>"#,
    r#"<svg><a><text y="20">x</text></a></svg>"#
)]
#[case::upper_case_javascript_link(
    r#"<svg><a XLINK:HREF="javascript:alert(1)"><text y="20">x</text></a></svg>"#,
    r#"<svg><a><text y="20">x</text></a></svg>"#
)]
#[case::link_to_another_host(
    r#"<svg><a xlink:href="https://evil.com/"><text y="20">x</text></a></svg>"#,
    r#"<svg><a><text y="20">x</text></a></svg>"#
)]
#[case::link_to_an_allowed_host(
    r#"<svg><a xlink:href="https://trusted.com/"><text y="20">x</text></a></svg>"#,
    r#"<svg><a xlink:href="https://trusted.com/"><text y="20">x</text></a></svg>"#
)]
#[case::image_from_another_host(
    r#"<svg><image xlink:href="https://evil.com/a.png" /></svg>"#,
    "<svg><image></image></svg>"
)]
#[case::image_from_an_allowed_host(
    r#"<svg><image xlink:href="https://trusted.com/a.png" /></svg>"#,
    r#"<svg><image xlink:href="https://trusted.com/a.png"></image></svg>"#
)]
fn testXlinkHrefAttributeIsSanitized(#[case] input: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("svg", [])
        .allow_element("a", [])
        .allow_element("image", [])
        .allow_element("text", ["y"])
        .allow_attribute("xlink:href", "*")
        .allow_link_hosts(Some(&["trusted.com"]))
        .allow_media_hosts(Some(&["trusted.com"]));
    assert_eq!(expected, HtmlSanitizer::new(config).sanitize(input));
}

#[rstest]
#[case::canonical("0;url=https://evil.example/", r#"<meta http-equiv="refresh" />"#)]
#[case::whitespace_separator("0 url=https://evil.example/", r#"<meta http-equiv="refresh" />"#)]
#[case::no_url_keyword("0;https://evil.example/", r#"<meta http-equiv="refresh" />"#)]
#[case::whitespace_around_comma("9 , https://evil.example/", r#"<meta http-equiv="refresh" />"#)]
#[case::comma_separator("0,https://evil.example/", r#"<meta http-equiv="refresh" />"#)]
#[case::fractional_time(".5;url=https://evil.example/", r#"<meta http-equiv="refresh" />"#)]
#[case::incomplete_url_keyword("0;uhttps://evil.example/", r#"<meta http-equiv="refresh" />"#)]
#[case::quoted_url(
    "0;url=&#039;https://evil.example/&#039;",
    r#"<meta http-equiv="refresh" />"#
)]
#[case::unparsable_directive("0:https://evil.example/", r#"<meta http-equiv="refresh" />"#)]
#[case::vertical_tab_in_the_url_keyword(
    "0;url\x0B=https://trusted.example/x",
    r#"<meta http-equiv="refresh" />"#
)]
#[case::vertical_tab_as_separator(
    "0\x0Bhttps://trusted.example/x",
    r#"<meta http-equiv="refresh" />"#
)]
#[case::vertical_tab_before_the_time(
    "\x0B0;url=https://evil.example/",
    r#"<meta http-equiv="refresh" />"#
)]
#[case::unicode_whitespace_before_the_time(
    "\u{3000}0;url=https://evil.example/",
    r#"<meta http-equiv="refresh" />"#
)]
#[case::mixed_whitespace_before_the_time(
    " \u{2028}\x0B\u{205F}.5,https://evil.example/",
    r#"<meta http-equiv="refresh" />"#
)]
#[case::control_character_before_the_time(
    "\x1F0;url=https://evil.example/",
    r#"<meta http-equiv="refresh" />"#
)]
#[case::invisible_character_before_the_time(
    "\u{FEFF}0;url=https://evil.example/",
    r#"<meta http-equiv="refresh" />"#
)]
#[case::long_whitespace_before_the_time(&format!("{}\u{3000}0;url=https://evil.example/", " ".repeat(10000)), r#"<meta http-equiv="refresh" />"#)]
#[case::allowed_host(
    "0;url=https://trusted.example/x",
    r#"<meta http-equiv="refresh" content="0;url&#61;https://trusted.example/x" />"#
)]
#[case::allowed_host_without_url_keyword(
    "9 , https://trusted.example/x",
    r#"<meta http-equiv="refresh" content="9 , https://trusted.example/x" />"#
)]
#[case::allowed_host_after_unicode_whitespace(
    "\u{3000}0;url=https://trusted.example/x",
    "<meta http-equiv=\"refresh\" content=\"\u{3000}0;url&#61;https://trusted.example/x\" />"
)]
#[case::long_trailing_whitespace(&format!("0;url=https://trusted.example/x{}y", " ".repeat(2000)), &format!("<meta http-equiv=\"refresh\" content=\"0;url&#61;https://trusted.example/x{}y\" />", "%20".repeat(2000)))]
#[case::reload("5", r#"<meta http-equiv="refresh" content="5" />"#)]
#[case::reload_with_an_empty_url(
    "0;url&#61;",
    r#"<meta http-equiv="refresh" content="0;url&#61;" />"#
)]
#[case::reload_with_an_empty_quoted_url(
    "0;url&#61;&#039;&#039;",
    r#"<meta http-equiv="refresh" content="0;url&#61;&#039;&#039;" />"#
)]
#[case::empty_quoted_url_followed_by_another_quote(
    "0;url=&#039;&#039;/../admin/&#039;",
    r#"<meta http-equiv="refresh" content="0;url&#61;&#039;&#039;" />"#
)]
#[case::empty_double_quoted_url_followed_by_another_quote(
    "0;&#34;&#34;/../admin/&#34;",
    r#"<meta http-equiv="refresh" content="0;&#34;&#34;" />"#
)]
#[case::not_a_refresh_directive(
    "some text",
    r#"<meta http-equiv="refresh" content="some text" />"#
)]
#[case::letters_before_a_number("第2回", r#"<meta http-equiv="refresh" content="第2回" />"#)]
fn testMetaRefreshContentGrammar(#[case] content: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_static_elements()
        .allow_link_hosts(Some(&["trusted.example"]));
    assert_eq!(
        expected,
        HtmlSanitizer::new(config).sanitize_for(
            "head",
            format!(r#"<meta http-equiv="refresh" content="{content}">"#)
        )
    );
}

#[test]
fn testMetaRefreshIncompleteUrlKeyword() {
    let config = HtmlSanitizerConfig::new()
        .allow_static_elements()
        .allow_link_hosts(Some(&["trusted.example"]))
        .allow_relative_links(true);
    assert_eq!(
        r#"<meta http-equiv="refresh" />"#,
        HtmlSanitizer::new(config.clone()).sanitize_for(
            "head",
            r#"<meta http-equiv="refresh" content="0;url=https://evil.example/">"#
        )
    );
    for content in [
        "0;u//evil.example/",
        "0;ur//evil.example/",
        "0;url//evil.example/",
    ] {
        assert_eq!(
            format!(r#"<meta http-equiv="refresh" content="{content}" />"#),
            HtmlSanitizer::new(config.clone()).sanitize_for(
                "head",
                format!(r#"<meta http-equiv="refresh" content="{content}">"#)
            )
        );
    }
}

#[test]
fn testMaxInputLengthDoesNotCutAMultibyteCharacter() -> Result<(), Box<dyn std::error::Error>> {
    let config = HtmlSanitizerConfig::new().allow_safe_elements();
    assert_eq!(
        "<p>abcde</p>",
        sanitize(config.with_max_input_length(9)?, "<p>abcde§f</p>")
    );
    assert_eq!(
        "<p>abcde</p>",
        sanitize(config.with_max_input_length(10)?, "<p>abcde日f</p>")
    );
    assert_eq!(
        "<p>abcde日</p>",
        sanitize(config.with_max_input_length(11)?, "<p>abcde日f</p>")
    );
    assert_eq!(
        "abcde",
        HtmlSanitizer::new(config.with_max_input_length(6)?).sanitize_for("textarea", "abcde日")
    );
    Ok(())
}

#[test]
fn testSanitizeInvalidUtf8() {
    let sanitize = |config, input: &[u8]| HtmlSanitizer::new(config).sanitize(input);

    assert_eq!(
        "",
        sanitize(HtmlSanitizerConfig::new(), b"Invalid \xFF byte")
    );
    assert_eq!(
        "Hello ",
        sanitize(
            HtmlSanitizerConfig::new().with_max_input_length(7).unwrap(),
            "Hello é".as_bytes()
        )
    );
}

#[test]
fn testSanitizePlainTextForOtherContexts() {
    let sanitizer = HtmlSanitizer::new(HtmlSanitizerConfig::new().allow_element("pre", Vec::new()));

    assert_eq!("", sanitizer.sanitize_for("head", "Hello world"));
    assert_eq!(
        "Hello world",
        sanitizer.sanitize_for("pre", "\nHello world")
    );
}

/// The anonymous parser of `testSanitizePlainTextWithCustomParser`.
#[derive(Debug)]
struct UpperCaseParser;

impl Parser for UpperCaseParser {
    fn parse(&self, html: &str, context: &str) -> Option<ParsedNode> {
        NativeParser.parse(&html.to_ascii_uppercase(), context)
    }
}

#[test]
fn testSanitizePlainTextWithCustomParser() {
    let sanitizer =
        HtmlSanitizer::with_parser(HtmlSanitizerConfig::new(), Arc::new(UpperCaseParser));

    assert_eq!("HELLO WORLD", sanitizer.sanitize("Hello world"));
}

#[test]
fn testAllowSafeElementsAfterDropElement() {
    let config = HtmlSanitizerConfig::new()
        .drop_element("span")
        .allow_safe_elements();

    assert_eq!(
        "<span>Hello</span> world",
        sanitize(config, "<span>Hello</span> world")
    );
}

#[rstest]
#[case::space_after(
    r#"<a href="https://trusted.com/link ">Hello</a>"#,
    r#"<a href="https://trusted.com/link">Hello</a>"#
)]
#[case::spaces_around(
    "<a href=\"\n    https://trusted.com/a b\t\n\">Hello</a>",
    r#"<a href="https://trusted.com/a%20b">Hello</a>"#
)]
#[case::image(r#"<img src=" /image.png">"#, r#"<img src="/image.png" />"#)]
#[case::javascript(r#"<a href=" javascript:alert(1)">Hello</a>"#, "<a>Hello</a>")]
fn testSpacesAroundUrlsAreStripped(#[case] html: &str, #[case] expected: &str) {
    let config = HtmlSanitizerConfig::new()
        .allow_element("a", ["href"])
        .allow_element("img", ["src"])
        .allow_relative_medias(true);
    assert_eq!(expected, sanitize(config, html));
}
