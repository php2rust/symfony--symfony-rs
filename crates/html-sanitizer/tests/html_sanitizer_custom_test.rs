//! Port of Tests/HtmlSanitizerCustomTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer Tests/HtmlSanitizerCustomTest.php

use std::sync::Arc;

use rstest::rstest;
use symfony_html_sanitizer::{AttributeSanitizer, HtmlSanitizer, HtmlSanitizerConfig};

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
