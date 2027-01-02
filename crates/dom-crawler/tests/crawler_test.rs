//! Port of Symfony\Component\DomCrawler\Tests\CrawlerTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Tests/CrawlerTest.php

use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_dom_crawler::dom::{
    DomDocument, DomNode, XPathValue, libxml_clear_errors, libxml_get_errors,
};
use php2rs_rustfony_dom_crawler::field::{ChoiceFormField, FormField};
use php2rs_rustfony_dom_crawler::{
    Crawler, CrawlerInput, Error, Evaluation, Extracted, Form, NodeType, UriElement,
};

use crate::form_test::{json, json_value, list, numbered};

const DOCTYPE: &str = "<!DOCTYPE html>";

fn create_crawler(
    node: Option<CrawlerInput>,
    uri: Option<&str>,
    base_href: Option<&str>,
) -> Crawler {
    Crawler::new(node, uri, base_href).unwrap()
}

#[expect(clippy::unnecessary_wraps, reason = "Crawler::new() takes an Option")]
fn content(s: &str) -> Option<CrawlerInput> {
    Some(CrawlerInput::from(s))
}

fn doctyped(s: &str) -> Option<CrawlerInput> {
    content(&format!("{DOCTYPE}{s}"))
}

fn create_test_crawler(uri: Option<&str>) -> Crawler {
    let html = format!(
        "{DOCTYPE}{}",
        r#"
            <html>
                <body>
                    <a href="foo">Foo</a>
                    <a href="/foo">   Fabien's Foo   </a>
                    <a href="/foo">Fabien"s Foo</a>
                    <a href="/foo">' Fabien"s Foo</a>

                    <a href="/bar"><img alt="Bar"/></a>
                    <a href="/bar"><img alt="   Fabien's Bar   "/></a>
                    <a href="/bar"><img alt="Fabien&quot;s Bar"/></a>
                    <a href="/bar"><img alt="' Fabien&quot;s Bar"/></a>

                    <a href="?get=param">GetLink</a>

                    <a href="/example">Klausi|Claudiu</a>

                    <form action="foo" id="FooFormId">
                        <input type="text" value="TextValue" name="TextName" />
                        <input type="submit" value="FooValue" name="FooName" id="FooId" />
                        <input type="button" value="BarValue" name="BarName" id="BarId" />
                        <button value="ButtonValue" name="ButtonName" id="ButtonId" />
                    </form>

                    <input type="submit" value="FooBarValue" name="FooBarName" form="FooFormId" />
                    <input type="text" value="FooTextValue" name="FooTextName" form="FooFormId" />

                    <input type="image" alt="ImageAlt" form="FooFormId">
                    <button form="FooFormId">ButtonText</button>

                    <ul class="first">
                        <li class="first">One</li>
                        <li>Two</li>
                        <li>Three</li>
                    </ul>
                    <ul>
                        <li>One Bis</li>
                        <li>Two Bis</li>
                        <li>Three Bis</li>
                    </ul>
                    <p class="whitespace">
                        Elsa
                        &lt;3
                    </p>
                    <div id="parent">
                        <div id="child"></div>
                        <div id="child2" xmlns:foo="http://example.com"></div>
                    </div>
                    <div id="sibling"><img /></div>
                    <div id="complex-elements">
                        <div class="one"> Parent text <span>Child text</span> </div>
                        <div class="two"> <span>Child text</span> Parent text </div>
                        <div class="three"> Parent text <span>Child text</span> Parent text </div>
                        <div class="four">  <span>Child text</span>  </div>
                        <div class="five"><span>Child text</span>  <span>Another child</span></div>
                        <script class="six" type="text/javascript"> console.log("Test JavaScript content"); </script>
                    </div>
                </body>
            </html>
        "#
    );
    create_crawler(content(&html), uri, None)
}

fn create_test_xml_crawler(uri: Option<&str>) -> Crawler {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
            <entry xmlns="http://www.w3.org/2005/Atom" xmlns:media="http://search.yahoo.com/mrss/" xmlns:yt="http://gdata.youtube.com/schemas/2007">
                <id>tag:youtube.com,2008:video:kgZRZmEc9j4</id>
                <yt:accessControl action="comment" permission="allowed"/>
                <yt:accessControl action="videoRespond" permission="moderated"/>
                <media:group>
                    <media:title type="plain">Chordates - CrashCourse Biology #24</media:title>
                    <yt:aspectRatio>widescreen</yt:aspectRatio>
                </media:group>
                <media:category label="Music" scheme="http://gdata.youtube.com/schemas/2007/categories.cat">Music</media:category>
                <CaseSensitiveTag>Some Content</CaseSensitiveTag>
            </entry>"#;
    create_crawler(content(xml), uri, None)
}

fn create_dom_document() -> DomDocument {
    let dom = DomDocument::new();
    dom.load_xml(b"<html><div class=\"foo\"></div></html>");
    dom
}

fn create_node_list() -> Vec<DomNode> {
    let dom = create_dom_document();
    match dom.xpath_evaluate(b"//div", None, &[]).unwrap() {
        XPathValue::NodeList(nodes) => nodes,
        other => panic!("{other:?}"),
    }
}

fn attr(crawler: &Crawler, name: &str) -> Option<String> {
    crawler.attr(name, None).unwrap()
}

fn text(crawler: &Crawler) -> String {
    crawler.text(None, true).unwrap()
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "takes the call's result as it is"
)]
fn assert_invalid_argument<T: std::fmt::Debug>(result: Result<T, Error>) {
    assert!(
        matches!(result, Err(Error::InvalidArgument(_))),
        "{result:?}"
    );
}

#[test]
fn testConstructor() {
    let crawler = create_crawler(None, None, None);
    assert_eq!(crawler.count(), 0, "__construct() returns an empty crawler");

    let doc = create_dom_document();
    let node = doc.create_element("test").unwrap();

    let crawler = create_crawler(Some(node.into()), None, None);
    assert_eq!(
        crawler.count(),
        1,
        "__construct() takes a node as a first argument"
    );
}

#[test]
fn testGetUri() {
    let uri = "http://symfony.com";
    let crawler = create_crawler(None, Some(uri), None);
    assert_eq!(crawler.get_uri(), Some(uri));
}

#[test]
fn testGetBaseHref() {
    let base_href = "http://symfony.com";
    let crawler = create_crawler(None, None, Some(base_href));
    assert_eq!(crawler.get_base_href(), Some(base_href));
}

#[test]
fn testAdd() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add(Some(create_dom_document().into())).unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->add() adds nodes from a \\DOMDocument"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler.add(Some(create_node_list().into())).unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->add() adds nodes from a \\DOMNodeList"
    );

    let list: Vec<CrawlerInput> = create_node_list()
        .into_iter()
        .map(CrawlerInput::from)
        .collect();
    let mut crawler = create_crawler(None, None, None);
    crawler.add(Some(CrawlerInput::Nodes(list))).unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->add() adds nodes from an array of nodes"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler
        .add(Some(create_node_list().remove(0).into()))
        .unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->add() adds nodes from a \\DOMNode"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler
        .add(doctyped("<html><body>Foo</body></html>"))
        .unwrap();
    assert_eq!(
        text(&crawler.filter_xpath("//body").unwrap()),
        "Foo",
        "->add() adds nodes from a string"
    );
}

#[test]
fn testAddMultipleDocumentNode() {
    let mut crawler = create_test_crawler(None);
    let error = crawler
        .add_html_content(
            format!("{DOCTYPE}<html><div class=\"foo\"></html>").as_bytes(),
            "UTF-8",
        )
        .unwrap_err();
    assert_eq!(
        error,
        Error::InvalidArgument(
            "Attaching DOM nodes from multiple documents in the same crawler is forbidden.".into()
        )
    );
}

#[test]
fn testAddHtmlContent() {
    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_html_content(
            format!("{DOCTYPE}<html><div class=\"foo\"></html>").as_bytes(),
            "UTF-8",
        )
        .unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addHtmlContent() adds nodes from an HTML string"
    );
}

#[test]
fn testAddHtmlContentWithBaseTag() {
    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_html_content(
            format!("{DOCTYPE}<html><head><base href=\"http://symfony.com\"></head><a href=\"/contact\"></a></html>").as_bytes(),
            "UTF-8",
        )
        .unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//base").unwrap(), "href").as_deref(),
        Some("http://symfony.com")
    );
    assert_eq!(
        crawler
            .filter_xpath("//a")
            .unwrap()
            .link("get")
            .unwrap()
            .get_uri()
            .unwrap(),
        "http://symfony.com/contact"
    );
}

#[test]
fn testAddHtmlContentCharset() {
    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_html_content(
            format!("{DOCTYPE}<html><div class=\"foo\">Tiếng Việt</html>").as_bytes(),
            "UTF-8",
        )
        .unwrap();
    assert_eq!(text(&crawler.filter_xpath("//div").unwrap()), "Tiếng Việt");
}

#[test]
fn testAddHtmlContentInvalidBaseTag() {
    let mut crawler = create_crawler(None, Some("http://symfony.com"), None);
    crawler
        .add_html_content(
            format!(
                "{DOCTYPE}<html><head><base target=\"_top\"></head><a href=\"/contact\"></a></html>"
            )
            .as_bytes(),
            "UTF-8",
        )
        .unwrap();
    let links = crawler.filter_xpath("//a").unwrap().links().unwrap();
    assert_eq!(
        links[0].get_uri().unwrap(),
        "http://symfony.com/contact",
        "->addHtmlContent() correctly handles a non-existent base tag href attribute"
    );
}

#[test]
fn testAddHtmlContentCharsetGbk() {
    let mut crawler = create_crawler(None, None, None);
    // gbk encode of <html><p>中文</p></html>
    let mut html = DOCTYPE.as_bytes().to_vec();
    html.extend_from_slice(b"<html><p>\xd6\xd0\xce\xc4</p></html>");
    crawler.add_html_content(&html, "gbk").unwrap();
    assert_eq!(text(&crawler.filter_xpath("//p").unwrap()), "中文");
}

#[test]
fn testAddXmlContent() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_xml_content(
        format!("{DOCTYPE}<html><div class=\"foo\"></div></html>").as_bytes(),
        "UTF-8",
    );
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addXmlContent() adds nodes from an XML string"
    );
}

#[test]
fn testAddXmlContentDoesNotExpandExternalEntities() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_xml_content(
        b"<?xml version=\"1.0\"?><!DOCTYPE r [<!ENTITY xxe SYSTEM \"file:///etc/hosts\">]><r>&xxe;</r>",
        "UTF-8",
    );
    assert_eq!(crawler.text(Some(""), true).unwrap(), "");
}

#[test]
fn testAddXmlContentCharset() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_xml_content(
        format!("{DOCTYPE}<html><div class=\"foo\">Tiếng Việt</div></html>").as_bytes(),
        "UTF-8",
    );
    assert_eq!(text(&crawler.filter_xpath("//div").unwrap()), "Tiếng Việt");
}

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's test, step by step")]
fn testAddContent() {
    let html = format!("{DOCTYPE}<html><div class=\"foo\"></html>");
    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(html.as_bytes(), Some("text/html; charset=UTF-8"))
        .unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addContent() adds nodes from an HTML string"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(html.as_bytes(), Some("text/html; charset=UTF-8; dir=RTL"))
        .unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addContent() adds nodes from an HTML string with extended content type"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler.add_content(html.as_bytes(), None).unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addContent() uses text/html as the default type"
    );

    let xml = format!("{DOCTYPE}<html><div class=\"foo\"></div></html>");
    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(xml.as_bytes(), Some("text/xml; charset=UTF-8"))
        .unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addContent() adds nodes from an XML string"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(xml.as_bytes(), Some("text/xml"))
        .unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addContent() adds nodes from an XML string"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler.add_content(b"foo bar", Some("text/plain")).unwrap();
    assert_eq!(
        crawler.count(),
        0,
        "->addContent() does nothing if the type is not (x|ht)ml"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(
            format!("{DOCTYPE}<html><meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\" /><span>中文</span></html>").as_bytes(),
            None,
        )
        .unwrap();
    assert_eq!(
        text(&crawler.filter_xpath("//span").unwrap()),
        "中文",
        "->addContent() guess wrong charset"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(
            format!("{DOCTYPE}<html><meta http-equiv=\"Content-Type\" content=\"text/html; charset=unicode\" /><div class=\"foo\"></html></html>").as_bytes(),
            None,
        )
        .unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addContent() ignores bad charset"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(
            format!("{DOCTYPE}<html><script>var foo = \"bär\";</script></html>").as_bytes(),
            Some("text/html; charset=UTF-8"),
        )
        .unwrap();
    assert_eq!(
        text(&crawler.filter_xpath("//script").unwrap()),
        "var foo = \"bär\";",
        "->addContent() does not interfere with script content"
    );

    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(
            format!("{DOCTYPE}<html><script>var foo = \"charset=utf-16\";</script></html>")
                .as_bytes(),
            Some("text/html; charset=UTF-8"),
        )
        .unwrap();
    assert_eq!(
        text(&crawler.filter_xpath("//script").unwrap()),
        "var foo = \"charset=utf-16\";",
        "->addContent() does not rewrite charsets found outside meta tags"
    );
}

#[test]
fn testAddContentNonUtf8() {
    let mut crawler = create_crawler(None, None, None);
    let source = format!(
        "{DOCTYPE}<html><head><meta charset=\"Shift_JIS\"></head><body>日本語</body></html>"
    );
    let (sjis, _, _) = encoding_rs::SHIFT_JIS.encode(&source);
    crawler.add_content(&sjis, None).unwrap();
    assert_eq!(
        text(&crawler.filter_xpath("//body").unwrap()),
        "日本語",
        "->addContent() can recognize \"Shift_JIS\" in html5 meta charset tag"
    );
}

#[test]
fn testAddContentIgnoresCharsetOutsideMetaTags() {
    let mut crawler = create_crawler(None, None, None);
    let mut html = format!("{DOCTYPE}<html><head><script charset=\"utf-8\" src=\"foo.js\"></script><meta http-equiv=\"Content-Type\" content=\"text/html; charset=ISO-8859-15\"></head><body><p>10").into_bytes();
    html.push(0xa4);
    html.extend_from_slice(b"</p></body></html>");
    crawler.add_content(&html, None).unwrap();
    assert_eq!(
        text(&crawler.filter_xpath("//p").unwrap()),
        "10€",
        "->addContent() reads the charset from the meta tag, not from a preceding script tag"
    );
}

#[test]
fn testAddDocument() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_document(&create_dom_document()).unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addDocument() adds nodes from a \\DOMDocument"
    );
}

#[test]
fn testAddNodeList() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_node_list(&create_node_list()).unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addNodeList() adds nodes from a \\DOMNodeList"
    );
}

#[test]
fn testAddNodes() {
    let list: Vec<CrawlerInput> = create_node_list()
        .into_iter()
        .map(CrawlerInput::from)
        .collect();
    let mut crawler = create_crawler(None, None, None);
    crawler.add_nodes(list).unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addNodes() adds nodes from an array of nodes"
    );
}

#[test]
fn testAddNode() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_node(&create_node_list()[0]).unwrap();
    assert_eq!(
        attr(&crawler.filter_xpath("//div").unwrap(), "class").as_deref(),
        Some("foo"),
        "->addNode() adds nodes from a \\DOMNode"
    );
}

#[test]
fn testClear() {
    let doc = create_dom_document();
    let node = doc.create_element("test").unwrap();
    let mut crawler = create_crawler(Some(node.into()), None, None);
    crawler.clear();
    assert_eq!(
        crawler.count(),
        0,
        "->clear() removes all the nodes from the crawler"
    );
}

#[test]
fn testEq() {
    let crawler = create_test_crawler(None).filter_xpath("//li").unwrap();
    assert_eq!(
        text(&crawler.eq(1)),
        "Two",
        "->eq() returns the nth node of the list"
    );
    assert_eq!(
        crawler.eq(100).count(),
        0,
        "->eq() returns an empty crawler if the nth node does not exist"
    );
}

#[test]
fn testNormalizeWhiteSpace() {
    let crawler = create_test_crawler(None).filter_xpath("//p").unwrap();
    assert_eq!(
        crawler.text(None, true).unwrap(),
        "Elsa <3",
        "->text(null, true) returns the text with normalized whitespace"
    );
    assert_ne!(crawler.text(None, false).unwrap(), "Elsa <3");
}

#[test]
fn testEach() {
    let data = create_test_crawler(None)
        .filter_xpath("//ul[1]/li")
        .unwrap()
        .each(|node, i| format!("{i}-{}", text(&node)));
    assert_eq!(
        data,
        ["0-One", "1-Two", "2-Three"],
        "->each() executes an anonymous function on each node of the list"
    );
}

#[test]
fn testIteration() {
    let crawler = create_test_crawler(None).filter_xpath("//li").unwrap();
    assert!(
        crawler.iter().all(DomNode::is_element),
        "Iterating a Crawler gives DOMElement instances"
    );
}

#[test]
fn testSlice() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//ul[1]/li")
        .unwrap();
    assert_eq!(
        crawler.slice(0, None).count(),
        3,
        "->slice() does not slice the nodes in the list if any param is entered"
    );
    assert_eq!(
        crawler.slice(1, Some(1)).count(),
        1,
        "->slice() slices the nodes in the list"
    );
}

#[test]
fn testReduce() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//ul[1]/li")
        .unwrap();
    let nodes = crawler.reduce(|_, i| 1 != i);
    assert_eq!(nodes.count(), 2, "->reduce() filters the nodes in the list");
}

#[test]
fn testAttr() {
    assert_eq!(
        attr(
            &create_test_crawler(None).filter_xpath("//li").unwrap(),
            "class"
        )
        .as_deref(),
        Some("first")
    );
    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .attr("class", None),
    );
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//notexists")
            .unwrap()
            .attr("class", Some("my value"))
            .unwrap()
            .as_deref(),
        Some("my value")
    );
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//li")
            .unwrap()
            .attr("attr-not-exists", Some("my value"))
            .unwrap()
            .as_deref(),
        Some("my value")
    );
}

#[test]
fn testMissingAttrValueIsNull() {
    let mut crawler = create_crawler(None, None, None);
    crawler
        .add_content(
            format!(
                "{DOCTYPE}<html><div non-empty-attr=\"sample value\" empty-attr=\"\"></div></html>"
            )
            .as_bytes(),
            Some("text/html; charset=UTF-8"),
        )
        .unwrap();
    let div = crawler.filter_xpath("//div").unwrap();
    assert_eq!(
        attr(&div, "non-empty-attr").as_deref(),
        Some("sample value"),
        "->attr() reads non-empty attributes correctly"
    );
    assert_eq!(
        attr(&div, "empty-attr").as_deref(),
        Some(""),
        "->attr() reads empty attributes correctly"
    );
    assert_eq!(
        attr(&div, "missing-attr"),
        None,
        "->attr() reads missing attributes correctly"
    );
}

#[test]
fn testNodeName() {
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//li")
            .unwrap()
            .node_name()
            .unwrap(),
        "li"
    );
    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .node_name(),
    );
}

#[test]
fn testText() {
    assert_eq!(
        text(&create_test_crawler(None).filter_xpath("//li").unwrap()),
        "One",
        "->text() returns the node value of the first element of the node list"
    );
    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .text(None, true),
    );
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .text(Some("my value"), true)
            .unwrap(),
        "my value"
    );
}

#[test]
fn testInnerText() {
    let cases = [
        (
            "//*[@id=\"complex-elements\"]/*[@class=\"one\"]",
            "Parent text Child text",
            "Parent text",
            " Parent text ",
        ),
        (
            "//*[@id=\"complex-elements\"]/*[@class=\"two\"]",
            "Child text Parent text",
            "Parent text",
            " ",
        ),
        (
            "//*[@id=\"complex-elements\"]/*[@class=\"three\"]",
            "Parent text Child text Parent text",
            "Parent text",
            " Parent text ",
        ),
        (
            "//*[@id=\"complex-elements\"]/*[@class=\"four\"]",
            "Child text",
            "",
            "  ",
        ),
        (
            "//*[@id=\"complex-elements\"]/*[@class=\"five\"]",
            "Child text Another child",
            "",
            "  ",
        ),
        (
            "//*[@id=\"complex-elements\"]/*[@class=\"six\"]",
            "console.log(\"Test JavaScript content\");",
            "console.log(\"Test JavaScript content\");",
            " console.log(\"Test JavaScript content\"); ",
        ),
    ];
    for (query, expected_text, expected_inner_text, expected_raw) in cases {
        let crawler = create_test_crawler(None).filter_xpath(query).unwrap();
        assert_eq!(crawler.count(), 1, "{query}");
        assert_eq!(text(&crawler), expected_text, "{query}");
        assert_eq!(crawler.inner_text(true), expected_inner_text, "{query}");
        assert_eq!(crawler.inner_text(false), expected_raw, "{query}");
    }
}

/// `trim(preg_replace('~>\s+<~', '><', $html))`.
fn squeeze(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(gt) = rest.find('>') {
        out.push_str(&rest[..=gt]);
        rest = &rest[gt + 1..];
        let ws = rest.len() - rest.trim_start().len();
        if ws > 0 && rest[ws..].starts_with('<') {
            rest = &rest[ws..];
        }
    }
    out.push_str(rest);
    out.trim().to_owned()
}

#[test]
fn testHtml() {
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//a[5]")
            .unwrap()
            .html(None)
            .unwrap(),
        "<img alt=\"Bar\">"
    );
    assert_eq!(
        squeeze(
            &create_test_crawler(None)
                .filter_xpath("//form[@id=\"FooFormId\"]")
                .unwrap()
                .html(None)
                .unwrap()
        ),
        "<input type=\"text\" value=\"TextValue\" name=\"TextName\"><input type=\"submit\" value=\"FooValue\" name=\"FooName\" id=\"FooId\"><input type=\"button\" value=\"BarValue\" name=\"BarName\" id=\"BarId\"><button value=\"ButtonValue\" name=\"ButtonName\" id=\"ButtonId\"><input type=\"submit\" value=\"FooBarValue\" name=\"FooBarName\" form=\"FooFormId\"><input type=\"text\" value=\"FooTextValue\" name=\"FooTextName\" form=\"FooFormId\"><input type=\"image\" alt=\"ImageAlt\" form=\"FooFormId\"></button>"
    );
    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .html(None),
    );
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .html(Some("my value"))
            .unwrap(),
        "my value"
    );
}

#[test]
fn testEmojis() {
    let crawler = create_crawler(
        content("<head></head><body><p>Hey 👋</p></body>"),
        None,
        None,
    );
    assert_eq!(
        crawler.html(None).unwrap(),
        "<head></head><body><p>Hey 👋</p></body>"
    );
}

#[test]
fn testExtract() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//ul[1]/li")
        .unwrap();
    let one = |s: &str| Extracted::One(s.to_owned());
    let many = |v: &[&str]| Extracted::Many(v.iter().map(|s| (*s).to_owned()).collect());

    assert_eq!(
        crawler.extract(&["_text"]),
        [one("One"), one("Two"), one("Three")]
    );
    assert_eq!(
        crawler.extract(&["_text", "class"]),
        [
            many(&["One", "first"]),
            many(&["Two", ""]),
            many(&["Three", ""])
        ]
    );
    assert_eq!(
        crawler.extract(&[]),
        [many(&[]), many(&[]), many(&[])],
        "->extract() returns empty arrays if the attribute list is empty"
    );
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .extract(&["_text"]),
        [],
        "->extract() returns an empty array if the node list is empty"
    );
    assert_eq!(
        crawler.extract(&["_text", "_name"]),
        [
            many(&["One", "li"]),
            many(&["Two", "li"]),
            many(&["Three", "li"])
        ]
    );
}

#[test]
fn testFilterXpathComplexQueries() {
    let crawler = create_test_crawler(None).filter_xpath("//body").unwrap();

    assert_eq!(crawler.filter_xpath("/input").unwrap().count(), 0);
    assert_eq!(crawler.filter_xpath("/body").unwrap().count(), 0);
    assert_eq!(crawler.filter_xpath("./body").unwrap().count(), 1);
    assert_eq!(crawler.filter_xpath(".//body").unwrap().count(), 1);
    assert_eq!(crawler.filter_xpath(".//input").unwrap().count(), 6);
    assert_eq!(
        crawler
            .filter_xpath("//form")
            .unwrap()
            .filter_xpath("//button | //input")
            .unwrap()
            .count(),
        7
    );
    assert_eq!(crawler.filter_xpath("body").unwrap().count(), 1);
    assert_eq!(
        crawler.filter_xpath("//button | //input").unwrap().count(),
        8
    );
    assert_eq!(crawler.filter_xpath("//body").unwrap().count(), 1);
    assert_eq!(
        crawler
            .filter_xpath("descendant-or-self::body")
            .unwrap()
            .count(),
        1
    );
    assert_eq!(
        crawler
            .filter_xpath("//div[@id=\"parent\"]")
            .unwrap()
            .filter_xpath("./div")
            .unwrap()
            .count(),
        1,
        "A child selection finds only the current div"
    );
    assert_eq!(
        crawler
            .filter_xpath("//div[@id=\"parent\"]")
            .unwrap()
            .filter_xpath("descendant::div")
            .unwrap()
            .count(),
        3,
        "A descendant selector matches the current div and its child"
    );
    assert_eq!(
        crawler
            .filter_xpath("//div[@id=\"parent\"]")
            .unwrap()
            .filter_xpath("//div")
            .unwrap()
            .count(),
        3,
        "A descendant selector matches the current div and its child"
    );
    assert_eq!(
        crawler.filter_xpath("(//a | //div)//img").unwrap().count(),
        5
    );
    assert_eq!(
        crawler
            .filter_xpath("((//a | //div)//img | //ul)")
            .unwrap()
            .count(),
        7
    );
    assert_eq!(
        crawler
            .filter_xpath("( ( //a | //div )//img | //ul )")
            .unwrap()
            .count(),
        7
    );
    assert_eq!(
        crawler
            .filter_xpath("//a[./@href][((./@id = 'Klausi|Claudiu' or normalize-space(string(.)) = 'Klausi|Claudiu' or ./@title = 'Klausi|Claudiu' or ./@rel = 'Klausi|Claudiu') or .//img[./@alt = 'Klausi|Claudiu'])]").unwrap()
            .count(),
        1
    );
}

#[test]
fn testFilterXPath() {
    let crawler = create_test_crawler(None).filter_xpath("//ul").unwrap();
    assert_eq!(
        crawler.filter_xpath("//li").unwrap().count(),
        6,
        "->filterXPath() filters the node list with the XPath expression"
    );

    let crawler = create_test_crawler(None);
    assert_eq!(
        crawler
            .filter_xpath("//body")
            .unwrap()
            .filter_xpath("//button")
            .unwrap()
            .ancestors()
            .unwrap()
            .count(),
        3,
        "->filterXpath() preserves ancestors when chained"
    );
}

#[test]
fn testFilterRemovesDuplicates() {
    let crawler = create_test_crawler(None)
        .filter("html, body")
        .unwrap()
        .filter("li")
        .unwrap();
    assert_eq!(
        crawler.count(),
        6,
        "The crawler removes duplicates when filtering."
    );
}

#[test]
fn testFilterXPathWithDefaultNamespace() {
    let crawler = create_test_xml_crawler(None)
        .filter_xpath("//default:entry/default:id")
        .unwrap();
    assert_eq!(
        crawler.count(),
        1,
        "->filterXPath() automatically registers a namespace"
    );
    assert_eq!(text(&crawler), "tag:youtube.com,2008:video:kgZRZmEc9j4");
}

#[test]
fn testFilterXPathWithCustomDefaultNamespace() {
    let mut crawler = create_test_xml_crawler(None);
    crawler.set_default_namespace_prefix("x");
    let crawler = crawler.filter_xpath("//x:entry/x:id").unwrap();
    assert_eq!(
        crawler.count(),
        1,
        "->filterXPath() lets to override the default namespace prefix"
    );
    assert_eq!(text(&crawler), "tag:youtube.com,2008:video:kgZRZmEc9j4");
}

#[test]
fn testFilterXPathWithNamespace() {
    let crawler = create_test_xml_crawler(None)
        .filter_xpath("//yt:accessControl")
        .unwrap();
    assert_eq!(
        crawler.count(),
        2,
        "->filterXPath() automatically registers a namespace"
    );
}

#[test]
fn testFilterXPathWithMultipleNamespaces() {
    let crawler = create_test_xml_crawler(None)
        .filter_xpath("//media:group/yt:aspectRatio")
        .unwrap();
    assert_eq!(
        crawler.count(),
        1,
        "->filterXPath() automatically registers multiple namespaces"
    );
    assert_eq!(text(&crawler), "widescreen");
}

#[test]
fn testFilterXPathWithManuallyRegisteredNamespace() {
    let mut crawler = create_test_xml_crawler(None);
    crawler.register_namespace("m", "http://search.yahoo.com/mrss/");
    let crawler = crawler.filter_xpath("//m:group/yt:aspectRatio").unwrap();
    assert_eq!(
        crawler.count(),
        1,
        "->filterXPath() uses manually registered namespace"
    );
    assert_eq!(text(&crawler), "widescreen");
}

#[test]
fn testFilterXPathWithAnUrl() {
    let crawler = create_test_xml_crawler(None)
        .filter_xpath(
            "//media:category[@scheme=\"http://gdata.youtube.com/schemas/2007/categories.cat\"]",
        )
        .unwrap();
    assert_eq!(crawler.count(), 1);
    assert_eq!(text(&crawler), "Music");
}

#[test]
fn testCaseSentivity() {
    let crawler = create_test_xml_crawler(None)
        .filter_xpath("//*[local-name() = \"CaseSensitiveTag\"]")
        .unwrap();
    assert_eq!(crawler.count(), 1);
    assert_eq!(text(&crawler), "Some Content");
    assert_eq!(crawler.node_name().unwrap(), "CaseSensitiveTag");
}

#[test]
fn testFilterXPathWithFakeRoot() {
    let crawler = create_test_crawler(None);
    assert_eq!(crawler.filter_xpath(".").unwrap().count(), 0);
    assert_eq!(crawler.filter_xpath("self::*").unwrap().count(), 0);
    assert_eq!(crawler.filter_xpath("self::_root").unwrap().count(), 0);
}

#[test]
fn testFilterXPathWithAncestorAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//form").unwrap();
    assert_eq!(
        crawler.filter_xpath("ancestor::*").unwrap().count(),
        0,
        "The fake root node has no ancestor nodes"
    );
}

#[test]
fn testFilterXPathWithAncestorOrSelfAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//form").unwrap();
    assert_eq!(
        crawler.filter_xpath("ancestor-or-self::*").unwrap().count(),
        0,
        "The fake root node has no ancestor nodes"
    );
}

#[test]
fn testFilterXPathWithAttributeAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//form").unwrap();
    assert_eq!(
        crawler.filter_xpath("attribute::*").unwrap().count(),
        0,
        "The fake root node has no attribute nodes"
    );
}

#[test]
fn testFilterXPathWithAttributeAxisAfterElementAxis() {
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//form/button/attribute::*")
            .unwrap()
            .count(),
        3
    );
}

#[test]
fn testFilterXPathWithChildAxis() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//div[@id=\"parent\"]")
        .unwrap();
    assert_eq!(
        crawler.filter_xpath("child::div").unwrap().count(),
        1,
        "A child selection finds only the current div"
    );
}

#[test]
fn testFilterXPathWithFollowingAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//a").unwrap();
    assert_eq!(
        crawler.filter_xpath("following::div").unwrap().count(),
        0,
        "The fake root node has no following nodes"
    );
}

#[test]
fn testFilterXPathWithFollowingSiblingAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//a").unwrap();
    assert_eq!(
        crawler
            .filter_xpath("following-sibling::div")
            .unwrap()
            .count(),
        0,
        "The fake root node has no following nodes"
    );
}

#[test]
fn testFilterXPathWithNamespaceAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//button").unwrap();
    assert_eq!(
        crawler.filter_xpath("namespace::*").unwrap().count(),
        0,
        "The fake root node has no namespace nodes"
    );
}

#[test]
fn testFilterXPathWithNamespaceAxisAfterElementAxis() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//div[@id=\"parent\"]/namespace::*")
        .unwrap();
    assert_eq!(
        crawler.filter_xpath("namespace::*").unwrap().count(),
        0,
        "Namespace axes cannot be requested"
    );
}

#[test]
fn testFilterXPathWithParentAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//button").unwrap();
    assert_eq!(
        crawler.filter_xpath("parent::*").unwrap().count(),
        0,
        "The fake root node has no parent nodes"
    );
}

#[test]
fn testFilterXPathWithPrecedingAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//form").unwrap();
    assert_eq!(
        crawler.filter_xpath("preceding::*").unwrap().count(),
        0,
        "The fake root node has no preceding nodes"
    );
}

#[test]
fn testFilterXPathWithPrecedingSiblingAxis() {
    let crawler = create_test_crawler(None).filter_xpath("//form").unwrap();
    assert_eq!(
        crawler
            .filter_xpath("preceding-sibling::*")
            .unwrap()
            .count(),
        0,
        "The fake root node has no preceding nodes"
    );
}

#[test]
fn testFilterXPathWithSelfAxes() {
    let crawler = create_test_crawler(None).filter_xpath("//a").unwrap();
    assert_eq!(
        crawler.filter_xpath("self::a").unwrap().count(),
        0,
        "The fake root node has no \"real\" element name"
    );
    assert_eq!(
        crawler.filter_xpath("self::a/img").unwrap().count(),
        0,
        "The fake root node has no \"real\" element name"
    );
    assert_eq!(crawler.filter_xpath("self::*/a").unwrap().count(), 10);
}

#[test]
fn testFilter() {
    let crawler = create_test_crawler(None).filter("ul").unwrap();
    assert_eq!(
        crawler.filter("li").unwrap().count(),
        6,
        "->filter() filters the node list with the CSS selector"
    );
}

#[test]
fn testFilterWithDefaultNamespace() {
    let crawler = create_test_xml_crawler(None)
        .filter("default|entry default|id")
        .unwrap();
    assert_eq!(
        crawler.count(),
        1,
        "->filter() automatically registers namespaces"
    );
    assert_eq!(text(&crawler), "tag:youtube.com,2008:video:kgZRZmEc9j4");
}

#[test]
fn testFilterWithNamespace() {
    let crawler = create_test_xml_crawler(None)
        .filter("yt|accessControl")
        .unwrap();
    assert_eq!(
        crawler.count(),
        2,
        "->filter() automatically registers namespaces"
    );
}

#[test]
fn testFilterWithMultipleNamespaces() {
    let crawler = create_test_xml_crawler(None)
        .filter("media|group yt|aspectRatio")
        .unwrap();
    assert_eq!(
        crawler.count(),
        1,
        "->filter() automatically registers namespaces"
    );
    assert_eq!(text(&crawler), "widescreen");
}

#[test]
fn testFilterWithDefaultNamespaceOnly() {
    let crawler = create_crawler(
        content(
            r#"<?xml version="1.0" encoding="UTF-8"?>
            <urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
                <url>
                    <loc>http://localhost/foo</loc>
                    <changefreq>weekly</changefreq>
                    <priority>0.5</priority>
                    <lastmod>2012-11-16</lastmod>
               </url>
               <url>
                    <loc>http://localhost/bar</loc>
                    <changefreq>weekly</changefreq>
                    <priority>0.5</priority>
                    <lastmod>2012-11-16</lastmod>
                </url>
            </urlset>
        "#,
        ),
        None,
        None,
    );
    assert_eq!(crawler.filter("url").unwrap().count(), 2);
}

#[test]
fn testSelectLink() {
    let crawler = create_test_crawler(None);
    assert_eq!(
        crawler.select_link("Fabien's Foo").count(),
        1,
        "->selectLink() selects links by the node values"
    );
    assert_eq!(
        crawler.select_link("Fabien's Bar").count(),
        1,
        "->selectLink() selects links by the alt attribute of a clickable image"
    );
    assert_eq!(
        crawler.select_link("Fabien\"s Foo").count(),
        2,
        "->selectLink() selects links by the node values"
    );
    assert_eq!(
        crawler.select_link("Fabien\"s Bar").count(),
        2,
        "->selectLink() selects links by the alt attribute of a clickable image"
    );
    assert_eq!(
        crawler.select_link("' Fabien\"s Foo").count(),
        1,
        "->selectLink() selects links by the node values"
    );
    assert_eq!(
        crawler.select_link("' Fabien\"s Bar").count(),
        1,
        "->selectLink() selects links by the alt attribute of a clickable image"
    );
    assert_eq!(
        crawler.select_link("Foo").count(),
        4,
        "->selectLink() selects links by the node values"
    );
    assert_eq!(
        crawler.select_link("Bar").count(),
        4,
        "->selectLink() selects links by the node values"
    );
}

#[test]
fn testSelectImage() {
    let crawler = create_test_crawler(None);
    assert_eq!(
        crawler.select_image("Fabien's Bar").count(),
        1,
        "->selectImage() selects images by alt attribute"
    );
    assert_eq!(
        crawler.select_image("Fabien\"s Bar").count(),
        2,
        "->selectImage() selects images by alt attribute"
    );
    assert_eq!(
        crawler.select_image("' Fabien\"s Bar").count(),
        1,
        "->selectImage() selects images by alt attribute"
    );
}

#[test]
fn testSelectButton() {
    let crawler = create_test_crawler(None);
    for value in [
        "FooValue",
        "FooName",
        "FooId",
        "BarValue",
        "BarName",
        "BarId",
        "ImageAlt",
        "ButtonValue",
        "ButtonName",
        "ButtonId",
        "ButtonText",
        "FooBarValue",
        "FooBarName",
    ] {
        assert_eq!(crawler.select_button(value).count(), 1, "{value}");
    }
}

#[test]
fn testSelectButtonWithSingleQuotesInNameAttribute() {
    let html = r#"<html lang="en">
<body>
    <div id="action">
        <a href="/index.php?r=site/login">Login</a>
    </div>
    <form id="login-form" action="/index.php?r=site/login" method="post">
        <button type="submit" name="Click 'Here'">Submit</button>
    </form>
</body>
</html>"#;
    let crawler = create_crawler(doctyped(html), None, None);
    assert_eq!(crawler.select_button("Click 'Here'").count(), 1);
}

#[test]
fn testSelectButtonWithDoubleQuotesInNameAttribute() {
    let html = r#"<html lang="en">
<body>
    <div id="action">
        <a href="/index.php?r=site/login">Login</a>
    </div>
    <form id="login-form" action="/index.php?r=site/login" method="post">
        <button type="submit" name='Click "Here"'>Submit</button>
    </form>
</body>
</html>"#;
    let crawler = create_crawler(doctyped(html), None, None);
    assert_eq!(crawler.select_button("Click \"Here\"").count(), 1);
}

#[test]
fn testLink() {
    let crawler = create_test_crawler(Some("http://example.com/bar/")).select_link("Foo");
    assert!(
        crawler.link("get").is_ok(),
        "->link() returns a Link instance"
    );
    assert_eq!(
        crawler.link("post").unwrap().get_method(),
        "POST",
        "->link() takes a method as its argument"
    );

    let crawler = create_test_crawler(Some("http://example.com/bar")).select_link("GetLink");
    assert_eq!(
        crawler.link("get").unwrap().get_uri().unwrap(),
        "http://example.com/bar?get=param"
    );

    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .link("get"),
    );
}

#[test]
fn testInvalidLink() {
    let crawler = create_test_crawler(Some("http://example.com/bar/"));
    let error = crawler
        .filter_xpath("//li/text()")
        .unwrap()
        .link("get")
        .unwrap_err();
    assert!(
        matches!(&error, Error::InvalidArgument(m) if m.contains("The selected node should be instance of DOMElement")),
        "{error:?}"
    );
}

#[test]
fn testInvalidLinks() {
    let crawler = create_test_crawler(Some("http://example.com/bar/"));
    let error = crawler
        .filter_xpath("//li/text()")
        .unwrap()
        .link("get")
        .unwrap_err();
    assert!(
        matches!(&error, Error::InvalidArgument(m) if m.contains("The selected node should be instance of DOMElement")),
        "{error:?}"
    );
}

#[test]
fn testImage() {
    let crawler = create_test_crawler(Some("http://example.com/bar/")).select_image("Bar");
    assert!(
        crawler.image().is_ok(),
        "->image() returns an Image instance"
    );
    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .image(),
    );
}

#[test]
fn testSelectLinkAndLinkFiltered() {
    let html = r#"<html lang="en">
<body>
    <div id="action">
        <a href="/index.php?r=site/login">Login</a>
    </div>
    <form id="login-form" action="/index.php?r=site/login" method="post">
        <button type="submit">Submit</button>
    </form>
</body>
</html>"#;
    let crawler = create_crawler(doctyped(html), None, None);
    let filtered = crawler
        .filter_xpath("descendant-or-self::*[@id = 'login-form']")
        .unwrap();
    assert_eq!(filtered.select_link("Login").count(), 0);
    assert_eq!(filtered.select_button("Submit").count(), 1);

    let filtered = crawler
        .filter_xpath("descendant-or-self::*[@id = 'action']")
        .unwrap();
    assert_eq!(filtered.select_link("Login").count(), 1);
    assert_eq!(filtered.select_button("Submit").count(), 0);

    assert_eq!(crawler.select_link("Login").select_link("Login").count(), 1);
    assert_eq!(
        crawler
            .select_button("Submit")
            .select_button("Submit")
            .count(),
        1
    );
}

#[test]
fn testChaining() {
    let crawler = create_crawler(
        doctyped("<div name=\"a\"><div name=\"b\"><div name=\"c\"></div></div></div>"),
        None,
        None,
    );
    assert_eq!(
        attr(
            &crawler
                .filter_xpath("//div")
                .unwrap()
                .filter_xpath("div")
                .unwrap()
                .filter_xpath("div")
                .unwrap(),
            "name"
        )
        .as_deref(),
        Some("a")
    );
}

#[test]
fn testLinks() {
    let crawler = create_test_crawler(Some("http://example.com/bar/")).select_link("Foo");
    assert_eq!(
        crawler.links().unwrap().len(),
        4,
        "->links() returns an array"
    );
    assert!(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .links()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testImages() {
    let crawler = create_test_crawler(Some("http://example.com/bar/")).select_image("Bar");
    assert_eq!(
        crawler.images().unwrap().len(),
        4,
        "->images() returns an array"
    );
    assert!(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .links()
            .unwrap()
            .is_empty()
    );
}

fn values(pairs: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in pairs {
        array.insert(*k, Value::from(*v));
    }
    array
}

#[test]
fn testForm() {
    let test_crawler = create_test_crawler(Some("http://example.com/bar/"));
    let crawler = test_crawler.select_button("FooValue");
    let crawler2 = test_crawler.select_button("FooBarValue");
    assert!(crawler.form(None, None).is_ok());
    assert!(crawler2.form(None, None).is_ok());

    assert_eq!(
        crawler
            .form(None, None)
            .unwrap()
            .get_form_node()
            .get_attribute("id"),
        crawler2
            .form(None, None)
            .unwrap()
            .get_form_node()
            .get_attribute("id"),
        "->form() works on elements with form attribute"
    );

    assert_eq!(
        crawler
            .form(Some(&values(&[("FooName", "FooBar")])), None)
            .unwrap()
            .get_values(),
        values(&[
            ("FooName", "FooBar"),
            ("TextName", "TextValue"),
            ("FooTextName", "FooTextValue")
        ])
    );
    assert_eq!(
        crawler.form(None, None).unwrap().get_values(),
        values(&[
            ("FooName", "FooValue"),
            ("TextName", "TextValue"),
            ("FooTextName", "FooTextValue")
        ])
    );
    assert_eq!(
        crawler2.form(None, None).unwrap().get_values(),
        values(&[
            ("FooBarName", "FooBarValue"),
            ("TextName", "TextValue"),
            ("FooTextName", "FooTextValue")
        ])
    );

    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .form(None, None),
    );
}

/// The form of a page with this select.
fn form_with_select(select: &str) -> Form {
    create_crawler(
        content(&format!("{DOCTYPE}<form>{select}</form>")),
        Some("http://example.com/"),
        None,
    )
    .filter("form")
    .unwrap()
    .form(None, None)
    .unwrap()
}

/// `$form['choice']`.
fn choice(form: &mut Form) -> &mut ChoiceFormField {
    form.get_mut("choice")
        .unwrap()
        .as_field_mut()
        .and_then(FormField::as_choice_mut)
        .unwrap()
}

const SAME_VALUE_OPTIONS: [&str; 2] = [
    r#"<option value="same" disabled>Disabled</option><option value="same">Enabled</option>"#,
    r#"<option value="same">Enabled</option><option value="same" disabled>Disabled</option>"#,
];

#[test]
fn testSelectByTextKeepsDuplicateOptionIdentity() {
    for options in SAME_VALUE_OPTIONS {
        let mut form = form_with_select(&format!(r#"<select name="choice">{options}</select>"#));

        choice(&mut form)
            .select_by_text(&Value::from("Disabled"))
            .unwrap();
        assert!(choice(&mut form).is_disabled());
        assert_eq!(json(&form.get_php_values()), "[]");

        choice(&mut form)
            .select_by_text(&Value::from("Enabled"))
            .unwrap();
        assert!(!choice(&mut form).is_disabled());
        assert_eq!(json(&form.get_php_values()), r#"{"choice":"same"}"#);
    }
}

#[test]
fn testSelectByTextKeepsDuplicateOptionIdentityOfMultipleSelects() {
    for options in SAME_VALUE_OPTIONS {
        let mut form = form_with_select(&format!(
            r#"<select name="choice[]" multiple>{options}</select>"#
        ));

        choice(&mut form)
            .select_by_text(&list(&["Disabled"]))
            .unwrap();
        assert_eq!(json(&form.get_php_values()), "[]");

        choice(&mut form)
            .select_by_text(&list(&["Enabled"]))
            .unwrap();
        assert_eq!(json(&form.get_php_values()), r#"{"choice":["same"]}"#);
    }
}

#[test]
fn testSelectByTextKeepsFirstMatchingDisabledOption() {
    let mut form = form_with_select(
        r#"<select name="choice"><option value="same" disabled>Same text</option><option value="same" selected>Same text</option></select>"#,
    );
    assert_eq!(json(&form.get_php_values()), r#"{"choice":"same"}"#);

    choice(&mut form)
        .select_by_text(&Value::from("Same text"))
        .unwrap();

    assert!(choice(&mut form).is_disabled());
    assert_eq!(json(&form.get_php_values()), "[]");
}

#[test]
fn testSelectByTextExcludesScriptText() {
    for (attributes, expected) in [("", "Foo Bar"), (r#" value=" raw 0 ""#, " raw 0 ")] {
        let mut form = form_with_select(&format!(
            "<select name=\"choice\"><option value=\"initial\" selected>Initial</option><option{attributes}> \tFoo<script>hidden</script>\n Bar \r</option></select>"
        ));

        choice(&mut form)
            .select_by_text(&Value::from(" \tFoo\nBar "))
            .unwrap();

        assert_eq!(*choice(&mut form).get_value(), Value::from(expected));
        assert_eq!(
            json(&form.get_php_values()),
            format!(r#"{{"choice":"{expected}"}}"#)
        );
    }
}

#[test]
fn testInvalidForm() {
    let crawler = create_test_crawler(Some("http://example.com/bar/"));
    let error = crawler
        .filter_xpath("//li/text()")
        .unwrap()
        .form(None, None)
        .unwrap_err();
    assert!(
        matches!(&error, Error::InvalidArgument(m) if m.contains("The selected node should be instance of DOMElement")),
        "{error:?}"
    );
}

#[test]
fn testLast() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//ul[1]/li")
        .unwrap();
    assert_eq!(text(&crawler.last()), "Three");
}

#[test]
fn testFirst() {
    let crawler = create_test_crawler(None).filter_xpath("//li").unwrap();
    assert_eq!(text(&crawler.first()), "One");
}

#[test]
fn testSiblings() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//li")
        .unwrap()
        .eq(1);
    let nodes = crawler.siblings().unwrap();
    assert_eq!(nodes.count(), 2);
    assert_eq!(text(&nodes.eq(0)), "One");
    assert_eq!(text(&nodes.eq(1)), "Three");

    let nodes = create_test_crawler(None)
        .filter_xpath("//li")
        .unwrap()
        .eq(0)
        .siblings()
        .unwrap();
    assert_eq!(nodes.count(), 2);
    assert_eq!(text(&nodes.eq(0)), "Two");
    assert_eq!(text(&nodes.eq(1)), "Three");

    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .siblings(),
    );
}

#[test]
fn testMatch() {
    let cases = [
        ("#foo", true, "#foo"),
        ("#foo", true, ".foo"),
        ("#foo", true, ".other"),
        ("#foo", false, ".bar"),
        ("#bar", true, "#bar"),
        ("#bar", true, ".bar"),
        ("#bar", true, ".other"),
        ("#bar", false, ".foo"),
        ("#foo", true, "body > div"),
        ("#foo", false, "div div"),
        ("#bar", true, "div div"),
        ("#bar", true, "#foo div"),
        ("#bar", false, "#bar div"),
    ];
    let html = r#"<html lang="en">
<body>
    <div id="foo" class="foo other">
        <div>
            <div id="bar" class="bar other"></div>
        </div>
    </div>
</body>
</html>"#;
    for (main_node_selector, expected, selector) in cases {
        let crawler = create_crawler(doctyped(html), None, None);
        let node = crawler.filter(main_node_selector).unwrap();
        assert_eq!(
            node.matches(selector).unwrap(),
            expected,
            "{main_node_selector} {selector}"
        );
    }
}

#[test]
fn testMatchWithPositionalSelector() {
    let crawler = create_crawler(
        doctyped(
            "<ul><li class=\"a\">One</li><li class=\"b\">Two</li><li class=\"c\">Three</li></ul>",
        ),
        None,
        None,
    );
    let items = crawler.filter("li").unwrap();

    assert!(items.eq(0).matches("li:first-child").unwrap());
    assert!(items.eq(1).matches("li:nth-child(2)").unwrap());
    assert!(items.eq(1).matches("li:nth-of-type(2)").unwrap());
    assert!(items.eq(2).matches("li:last-child").unwrap());

    assert!(!items.eq(0).matches("li:nth-child(2)").unwrap());
    assert!(!items.eq(2).matches("li:first-child").unwrap());
}

#[test]
fn testMatchAndChildrenWithNodeDetachedFromTheDocument() {
    let crawler = create_crawler(
        doctyped(
            "<html lang=\"en\"><body><div id=\"foo\"><span class=\"a\"></span></div></body></html>",
        ),
        None,
        None,
    );
    let foo = crawler.filter("#foo").unwrap();

    let foo_node = foo.get_node(0).unwrap().clone();
    let ol = foo_node.owner_document().create_element("ol").unwrap();
    foo_node
        .parent_node()
        .unwrap()
        .replace_child(&ol, &foo_node)
        .unwrap();

    assert!(foo.matches("#foo").unwrap());
    assert_eq!(
        attr(&foo.children(Some("span")).unwrap(), "class").as_deref(),
        Some("a")
    );
}

#[test]
fn testChildrenWithNodesFromSeveralTrees() {
    let crawler = create_crawler(
        doctyped(
            "<html lang=\"en\"><body><ul id=\"kept\"><li class=\"a\"></li></ul><ul id=\"cut\"><li class=\"b\"></li></ul></body></html>",
        ),
        None,
        None,
    );
    let kept = crawler
        .filter("#kept")
        .unwrap()
        .get_node(0)
        .unwrap()
        .clone();
    let cut = crawler.filter("#cut").unwrap().get_node(0).unwrap().clone();
    cut.parent_node().unwrap().remove_child(&cut).unwrap();

    let mut both = create_crawler(None, None, None);
    both.add(Some(kept.into())).unwrap();
    both.add(Some(cut.into())).unwrap();

    let classes = both
        .children(Some("li"))
        .unwrap()
        .each(|node, _| attr(&node, "class"));
    assert_eq!(classes, [Some("a".to_owned()), Some("b".to_owned())]);
}

#[test]
fn testClosestWithPositionalSelector() {
    let crawler = create_crawler(
        doctyped(
            "<ul><li class=\"a\">One</li><li class=\"b\">Two</li><li class=\"c\">Three</li></ul>",
        ),
        None,
        None,
    );
    let second = crawler.filter("li").unwrap().eq(1);

    let closest = second.closest("li:nth-child(2)").unwrap().unwrap();
    assert_eq!(attr(&closest, "class").as_deref(), Some("b"));
    assert!(second.closest("li:nth-child(3)").unwrap().is_none());
}

#[test]
fn testChildrenWithPositionalSelector() {
    let crawler = create_crawler(
        doctyped(
            "<ul><li class=\"a\">One</li><li class=\"b\">Two</li><li class=\"c\">Three</li></ul>",
        ),
        None,
        None,
    );
    let list = crawler.filter("ul").unwrap();

    assert_eq!(
        attr(&list.children(Some("li:nth-child(2)")).unwrap(), "class").as_deref(),
        Some("b")
    );
    assert_eq!(
        attr(&list.children(Some("li:first-child")).unwrap(), "class").as_deref(),
        Some("a")
    );
    assert_eq!(list.children(Some("li:nth-child(4)")).unwrap().count(), 0);
}

#[test]
fn testClosest() {
    let html = r#"<html lang="en">
<body>
    <div class="lorem2 ok">
        <div>
            <div class="lorem3 ko"></div>
        </div>
        <div class="lorem1 ok">
            <div id="foo" class="newFoo ok">
                <div class="lorem1 ko"></div>
            </div>
        </div>
    </div>
    <div class="lorem2 ko">
    </div>
</body>
</html>"#;
    let crawler = create_crawler(doctyped(html), None, None);
    let foo = crawler.filter("#foo").unwrap();

    let new_foo = foo.closest("#foo").unwrap().unwrap();
    assert_eq!(attr(&new_foo, "class").as_deref(), Some("newFoo ok"));

    let lorem1 = foo.closest(".lorem1").unwrap().unwrap();
    assert_eq!(attr(&lorem1, "class").as_deref(), Some("lorem1 ok"));

    let lorem2 = foo.closest(".lorem2").unwrap().unwrap();
    assert_eq!(attr(&lorem2, "class").as_deref(), Some("lorem2 ok"));

    assert!(foo.closest(".lorem3").unwrap().is_none());
    assert!(foo.closest(".not-found").unwrap().is_none());
}

#[test]
fn testClosestWithOrphanedNode() {
    let html = r#"<html lang="en">
<body>
    <div id="foo" class="newFoo ok">
        <div class="lorem1 ko"></div>
    </div>
</body>
</html>"#;
    let crawler = create_crawler(doctyped(html), None, None);
    let foo = crawler.filter("#foo").unwrap();
    let foo_node = foo.get_node(0).unwrap().clone();
    let ol = foo_node.owner_document().create_element("ol").unwrap();
    foo_node
        .parent_node()
        .unwrap()
        .replace_child(&ol, &foo_node)
        .unwrap();

    assert!(foo.closest("body").unwrap().is_none());
}

#[test]
fn testOuterHtml() {
    let html = r#"<html lang="en">
<body>
    <div class="foo">
    <ul>
        <li>1</li>
        <li>2</li>
        <li>3</li>
    </ul>
</body>
</html>"#;
    let crawler = create_crawler(doctyped(html), None, None);
    let output = crawler
        .filter("ul")
        .unwrap()
        .outer_html()
        .unwrap()
        .replace([' ', '\n'], "");
    assert_eq!(output, "<ul><li>1</li><li>2</li><li>3</li></ul>");
}

#[test]
fn testNextAll() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//li")
        .unwrap()
        .eq(1);
    let nodes = crawler.next_all().unwrap();
    assert_eq!(nodes.count(), 1);
    assert_eq!(text(&nodes.eq(0)), "Three");
    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .next_all(),
    );
}

#[test]
fn testPreviousAll() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//li")
        .unwrap()
        .eq(2);
    let nodes = crawler.previous_all().unwrap();
    assert_eq!(nodes.count(), 2);
    assert_eq!(text(&nodes.eq(0)), "Two");
    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .previous_all(),
    );
}

#[test]
fn testChildren() {
    let crawler = create_test_crawler(None).filter_xpath("//ul").unwrap();
    let nodes = crawler.children(None).unwrap();
    assert_eq!(nodes.count(), 3);
    assert_eq!(text(&nodes.eq(0)), "One");
    assert_eq!(text(&nodes.eq(1)), "Two");
    assert_eq!(text(&nodes.eq(2)), "Three");

    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .children(None),
    );

    let crawler = create_crawler(content("<p></p>"), None, None);
    assert!(
        crawler.filter("p").unwrap().children(None).is_ok(),
        "->children() does not trigger a notice if the node has no children"
    );
}

#[test]
fn testFilteredChildren() {
    let html = r#"<html lang="en">
<body>
    <div id="foo">
        <div class="lorem">
            <p class="lorem"></p>
        </div>
        <div class="lorem">
            <span class="lorem"></span>
        </div>
        <span class="ipsum"></span>
    </div>
</body>
</html>"#;
    let crawler = create_crawler(doctyped(html), None, None);
    let foo = crawler.filter("#foo").unwrap();

    assert_eq!(foo.children(None).unwrap().count(), 3);
    assert_eq!(foo.children(Some(".lorem")).unwrap().count(), 2);
    assert_eq!(foo.children(Some("div")).unwrap().count(), 2);
    assert_eq!(foo.children(Some("div.lorem")).unwrap().count(), 2);
    assert_eq!(foo.children(Some("span")).unwrap().count(), 1);
    assert_eq!(foo.children(Some("span.ipsum")).unwrap().count(), 1);
    assert_eq!(foo.children(Some(".ipsum")).unwrap().count(), 1);
}

#[test]
fn testAncestors() {
    let crawler = create_test_crawler(None).filter_xpath("//li[1]").unwrap();
    assert_eq!(crawler.ancestors().unwrap().count(), 3);
    assert_eq!(
        create_test_crawler(None)
            .filter_xpath("//html")
            .unwrap()
            .ancestors()
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn testAncestorsThrowsIfNodeListIsEmpty() {
    assert_invalid_argument(
        create_test_crawler(None)
            .filter_xpath("//ol")
            .unwrap()
            .ancestors(),
    );
}

#[test]
fn testBaseTag() {
    let cases: [(&str, &str, &str, Option<&str>, &str); 5] = [
        ("http://base.com", "link", "http://base.com/link", None, ""),
        (
            "//base.com",
            "link",
            "https://base.com/link",
            Some("https://domain.com"),
            "<base> tag can use a schema-less URL",
        ),
        (
            "path/",
            "link",
            "https://domain.com/path/link",
            Some("https://domain.com"),
            "<base> tag can set a path",
        ),
        (
            "http://base.com",
            "#",
            "http://base.com#",
            Some("http://domain.com/path/link"),
            "<base> tag does work with links to an anchor",
        ),
        (
            "http://base.com",
            "",
            "http://base.com",
            Some("http://domain.com/path/link"),
            "<base> tag does work with empty links",
        ),
    ];
    for (base_value, link_value, expected_uri, current_uri, description) in cases {
        let crawler = create_crawler(
            doctyped(&format!(
                "<html><base href=\"{base_value}\"><a href=\"{link_value}\"></a></html>"
            )),
            current_uri,
            None,
        );
        assert_eq!(
            crawler
                .filter_xpath("//a")
                .unwrap()
                .link("get")
                .unwrap()
                .get_uri()
                .unwrap(),
            expected_uri,
            "{description}"
        );
    }
}

#[test]
fn testBaseTagWithForm() {
    let cases: [(&str, &str, &str, Option<&str>, &str); 7] = [
        (
            "https://base.com/",
            "link/",
            "https://base.com/link/",
            Some("https://base.com/link/"),
            "<base> tag does work with a path and relative form action",
        ),
        (
            "/basepath",
            "/registration",
            "http://domain.com/registration",
            Some("http://domain.com/registration"),
            "<base> tag does work with a path and form action",
        ),
        (
            "/basepath",
            "",
            "http://domain.com/registration",
            Some("http://domain.com/registration"),
            "<base> tag does work with a path and empty form action",
        ),
        (
            "http://base.com/",
            "/registration",
            "http://base.com/registration",
            Some("http://domain.com/registration"),
            "<base> tag does work with a URL and form action",
        ),
        (
            "http://base.com/",
            "http://base.com/registration",
            "http://base.com/registration",
            None,
            "<base> tag does work with a URL and form action",
        ),
        (
            "http://base.com",
            "",
            "http://domain.com/path/form",
            Some("http://domain.com/path/form"),
            "<base> tag does work with a URL and an empty form action",
        ),
        (
            "http://base.com/path",
            "/registration",
            "http://base.com/registration",
            Some("http://domain.com/path/form"),
            "<base> tag does work with a URL and form action",
        ),
    ];
    for (base_value, action_value, expected_uri, current_uri, description) in cases {
        let crawler = create_crawler(
            doctyped(&format!(
                "<html><base href=\"{base_value}\"><form method=\"post\" action=\"{action_value}\"><button type=\"submit\" name=\"submit\"/></form></html>"
            )),
            current_uri,
            None,
        );
        assert_eq!(
            crawler
                .filter_xpath("//button")
                .unwrap()
                .form(None, None)
                .unwrap()
                .get_uri()
                .unwrap(),
            expected_uri,
            "{description}"
        );
    }
}

#[test]
fn testCountOfNestedElements() {
    let crawler = create_crawler(
        content(
            "<html><body><ul><li>List item 1<ul><li>Sublist item 1</li><li>Sublist item 2</ul></li></ul></body></html>",
        ),
        None,
        None,
    );
    assert_eq!(
        crawler
            .filter("li:contains(\"List item 1\")")
            .unwrap()
            .count(),
        1
    );
}

fn strings(evaluation: Evaluation) -> Vec<String> {
    match evaluation {
        Evaluation::Values(values) => values
            .into_iter()
            .map(|v| match v {
                XPathValue::String(s) => s,
                other => panic!("{other:?}"),
            })
            .collect(),
        Evaluation::Crawler(c) => panic!("{c:?}"),
    }
}

#[test]
fn testEvaluateReturnsTypedResultOfXPathExpressionOnADocumentSubset() {
    let crawler = create_test_crawler(None);
    let result = crawler
        .filter_xpath("//form/input")
        .unwrap()
        .evaluate("substring-before(@name, \"Name\")")
        .unwrap();
    assert_eq!(strings(result), ["Text", "Foo", "Bar"]);
}

#[test]
fn testEvaluateReturnsTypedResultOfNamespacedXPathExpressionOnADocumentSubset() {
    let crawler = create_test_xml_crawler(None);
    let result = crawler
        .filter_xpath("//yt:accessControl/@action")
        .unwrap()
        .evaluate("string(.)")
        .unwrap();
    assert_eq!(strings(result), ["comment", "videoRespond"]);
}

#[test]
fn testEvaluateReturnsTypedResultOfNamespacedXPathExpression() {
    let mut crawler = create_test_xml_crawler(None);
    crawler.register_namespace("youtube", "http://gdata.youtube.com/schemas/2007");
    let result = crawler
        .evaluate("string(//youtube:accessControl/@action)")
        .unwrap();
    assert_eq!(strings(result), ["comment"]);
}

#[test]
fn testEvaluateReturnsACrawlerIfXPathExpressionEvaluatesToANode() {
    let Evaluation::Crawler(crawler) = create_test_crawler(None)
        .evaluate("//form/input[1]")
        .unwrap()
    else {
        panic!("not a crawler");
    };
    assert_eq!(crawler.count(), 1);
    assert_eq!(crawler.first().node_name().unwrap(), "input");
}

#[test]
fn testEvaluateThrowsAnExceptionIfDocumentIsEmpty() {
    assert!(matches!(
        create_crawler(None, None, None).evaluate("//form/input[1]"),
        Err(Error::Logic(_))
    ));
}

#[test]
fn testAddHtmlContentUnsupportedCharset() {
    let mut crawler = create_crawler(None, None, None);
    let mut html = DOCTYPE.as_bytes().to_vec();
    html.extend(
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/windows-1250.html"
        ))
        .unwrap(),
    );
    crawler.add_html_content(&html, "Windows-1250").unwrap();
    assert_eq!(text(&crawler.filter_xpath("//p").unwrap()), "Žťčýů");
}

#[test]
fn testAddXmlContentWithErrors() {
    libxml_clear_errors();
    let mut crawler = create_crawler(None, None, None);
    crawler.add_xml_content(
        br##"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Strict//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd">
<html>
    <head>
    </head>
    <body>
        <nav><a href="#"><a href="#"></nav>
    </body>
</html>"##,
        "UTF-8",
    );
    assert!(libxml_get_errors().len() > 1);
    libxml_clear_errors();
}

#[test]
fn testAddHtml5() {
    // Ensure a bug specific to the DOM extension is fixed (see https://github.com/symfony/symfony/issues/28596)
    let mut crawler = create_crawler(None, None, None);
    crawler
        .add(doctyped("<html><body><h1><p>Foo</p></h1></body></html>"))
        .unwrap();
    assert_eq!(
        text(&crawler.filter_xpath("//h1").unwrap()),
        "Foo",
        "->add() adds nodes from a string"
    );
}

#[test]
fn testHtml5ParserParseContentStartingWithValidHeading() {
    let html = format!("{DOCTYPE}<html><body><h1><p>Foo</p></h1></body></html>");
    let bom = "\u{FEFF}";
    let cases = [
        ("BOM first", format!("{bom}{html}")),
        ("Single comment", format!("<!-- comment -->{html}")),
        (
            "Multiline comment",
            format!("<!-- \n multiline comment \n -->{html}"),
        ),
        ("Several comments", format!("<!--c--> <!--cc-->{html}")),
        ("Whitespaces", format!("    {html}")),
        ("All together", format!("{bom}  <!--c-->{html}")),
    ];
    for (name, content) in cases {
        let mut crawler = create_crawler(None, None, None);
        crawler
            .add_html_content(content.as_bytes(), "UTF-8")
            .unwrap();
        assert_eq!(
            text(&crawler.filter_xpath("//h1").unwrap()),
            "Foo",
            "{name}"
        );
    }
}

#[test]
fn testHtml5MalformedContent() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_html_content(b"<script&>", "UTF-8").unwrap();
    assert_eq!(crawler.html(None).unwrap(), "<head></head><body></body>");
}

#[test]
fn testAlpineJs() {
    let mut crawler = create_crawler(None, None, None);
    let html = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/alpine-js.html"
    ))
    .unwrap();
    crawler.add_html_content(&html, "UTF-8").unwrap();
    assert_eq!(crawler.filter_xpath("//button").unwrap().count(), 1);
    assert_eq!(crawler.filter_xpath("//div").unwrap().count(), 3);
}

#[test]
fn testInvalidCharset() {
    let email = "Content-Type: text/html; charset=foobar\n\n<!DOCTYPE html><html><body>One Two Three</body></html>";
    let crawler = create_crawler(content(email), None, None);
    // Not really needed anymore, since the test would already have crashed with: ValueError: Dom\HTMLDocument::createFromString(): Argument #3 ($overrideEncoding) must be a valid document encoding
    assert_eq!(
        text(&crawler),
        "Content-Type: text/html; charset=foobar One Two Three"
    );
}

#[test]
fn node_types() {
    let crawler = create_test_crawler(None)
        .filter_xpath("//li/text()")
        .unwrap();
    assert_eq!(crawler.get_node(0).unwrap().node_type(), NodeType::Text);
}

/// `provideHtmlFormValues()`: the fields, the values as JSON, the value
/// set and the only available option.
type HtmlFormValues = (
    &'static str,
    &'static str,
    &'static str,
    Option<(&'static str, &'static str)>,
    Option<&'static str>,
);

#[test]
#[expect(clippy::too_many_lines, reason = "upstream's provider rows")]
fn testHtmlFormValues() {
    let cases: [HtmlFormValues; 30] = [
        (
            "reset and button inputs",
            "<input type=\"reset\" name=\"reset\" value=\"reset\"><input type=\"button\" name=\"button\" value=\"button\"><input name=\"kept\" value=\"yes\">",
            "{\"kept\":\"yes\"}",
            None,
            None,
        ),
        (
            "zero option text",
            "<select name=\"choice\"><option>0</option></select>",
            "{\"choice\":\"0\"}",
            None,
            Some("0"),
        ),
        (
            "ASCII option whitespace",
            "<select name=\"choice\"><option selected>\n  Two \t\n\x0C\r words  </option></select>",
            "{\"choice\":\"Two words\"}",
            None,
            Some("Two words"),
        ),
        (
            "nonbreaking option whitespace",
            "<select name=\"choice\"><option>&nbsp;One&nbsp;&nbsp;Two&nbsp;</option></select>",
            "{\"choice\":\"\u{A0}One\u{A0}\u{A0}Two\u{A0}\"}",
            None,
            Some("\u{A0}One\u{A0}\u{A0}Two\u{A0}"),
        ),
        (
            "explicit option value",
            "<select name=\"choice\"><option value=\"  raw  \">ignored</option></select>",
            "{\"choice\":\"  raw  \"}",
            None,
            Some("  raw  "),
        ),
        (
            "script option text",
            "<select name=\"choice\"><option>A<script type=\"application/json\">ignored</script>B</option></select>",
            "{\"choice\":\"AB\"}",
            None,
            Some("AB"),
        ),
        (
            "nested script option text",
            "<select name=\"choice\"><option>A<span><script>ignored</script>B</span>C</option></select>",
            "{\"choice\":\"ABC\"}",
            None,
            Some("ABC"),
        ),
        (
            "script-only option",
            "<select name=\"choice\"><option><script>ignored</script></option></select>",
            "{\"choice\":\"\"}",
            None,
            Some(""),
        ),
        (
            "explicit empty option value",
            "<select name=\"choice\"><option value=\"\">A<script>ignored</script>B</option></select>",
            "{\"choice\":\"\"}",
            None,
            Some(""),
        ),
        (
            "disabled first option",
            "<select name=\"choice\"><option disabled>foo</option><option>bar</option></select>",
            "{\"choice\":\"bar\"}",
            None,
            None,
        ),
        (
            "disabled first optgroup",
            "<select name=\"choice\"><optgroup disabled><option>foo</option></optgroup><optgroup><option>bar</option></optgroup></select>",
            "{\"choice\":\"bar\"}",
            None,
            None,
        ),
        (
            "selected disabled option",
            "<select name=\"choice\"><option selected disabled>foo</option><option>bar</option></select>",
            "[]",
            None,
            None,
        ),
        (
            "selected disabled optgroup",
            "<select name=\"choice\"><optgroup disabled><option selected>foo</option></optgroup><option>bar</option></select>",
            "[]",
            None,
            None,
        ),
        (
            "manual selection outside disabled optgroup",
            "<select name=\"choice\"><optgroup disabled><option selected>foo</option></optgroup><option>bar</option></select>",
            "{\"choice\":\"bar\"}",
            Some(("choice", "bar")),
            None,
        ),
        (
            "all options disabled",
            "<select name=\"choice\"><option disabled>foo</option><optgroup disabled><option>bar</option></optgroup></select>",
            "[]",
            None,
            None,
        ),
        (
            "unselected listbox",
            "<select name=\"choice\" size=\"2\"><option>foo</option><option>bar</option></select>",
            "[]",
            None,
            None,
        ),
        (
            "manual listbox selection",
            "<select name=\"choice\" size=\"2\"><option>foo</option><option>bar</option></select>",
            "{\"choice\":\"foo\"}",
            Some(("choice", "foo")),
            None,
        ),
        (
            "size integer prefix one",
            "<select name=\"choice\" size=\"1e2\"><option>foo</option><option>bar</option></select>",
            "{\"choice\":\"foo\"}",
            None,
            None,
        ),
        (
            "size integer prefix two",
            "<select name=\"choice\" size=\"2junk\"><option>foo</option><option>bar</option></select>",
            "[]",
            None,
            None,
        ),
        (
            "size leading ASCII whitespace",
            "<select name=\"choice\" size=\" \t\n\r+2\"><option>foo</option><option>bar</option></select>",
            "[]",
            None,
            None,
        ),
        (
            "size leading nonbreaking space",
            "<select name=\"choice\" size=\"&nbsp;2\"><option>foo</option><option>bar</option></select>",
            "{\"choice\":\"foo\"}",
            None,
            None,
        ),
        (
            "disabled fieldset controls",
            "<fieldset disabled><input name=\"text\" value=\"text\"><input type=\"checkbox\" name=\"checkbox\" checked><input type=\"radio\" name=\"radio\" checked><select name=\"choice\"><option>foo</option></select><textarea name=\"textarea\">text</textarea></fieldset><input name=\"kept\" value=\"yes\">",
            "{\"kept\":\"yes\"}",
            None,
            None,
        ),
        (
            "first and later legends",
            "<fieldset disabled><legend><input name=\"first\" value=\"one\"></legend><legend><input name=\"later\" value=\"two\"></legend></fieldset>",
            "{\"first\":\"one\"}",
            None,
            None,
        ),
        (
            "nested fieldset legend",
            "<fieldset disabled><legend><input name=\"first\" value=\"one\"></legend><fieldset><legend><input name=\"nested\" value=\"two\"></legend></fieldset></fieldset>",
            "{\"first\":\"one\"}",
            None,
            None,
        ),
        (
            "same-valued checked radio",
            "<fieldset disabled><input type=\"radio\" name=\"radio\" value=\"foo\"></fieldset><input type=\"radio\" name=\"radio\" value=\"foo\" checked>",
            "{\"radio\":\"foo\"}",
            None,
            None,
        ),
        (
            "same-valued manual radio",
            "<fieldset disabled><input type=\"radio\" name=\"radio\" value=\"foo\"></fieldset><input type=\"radio\" name=\"radio\" value=\"foo\">",
            "{\"radio\":\"foo\"}",
            Some(("radio", "foo")),
            None,
        ),
        (
            "duplicate selected enabled option",
            "<select name=\"choice\"><option disabled>foo</option><option selected>foo</option></select>",
            "{\"choice\":\"foo\"}",
            None,
            None,
        ),
        (
            "duplicate manual first disabled option",
            "<select name=\"choice\"><option disabled>foo</option><option selected>foo</option></select>",
            "[]",
            Some(("choice", "foo")),
            None,
        ),
        (
            "duplicate selected disabled option",
            "<select name=\"choice\"><option>foo</option><option selected disabled>foo</option></select>",
            "[]",
            None,
            None,
        ),
        (
            "duplicate manual first enabled option",
            "<select name=\"choice\"><option>foo</option><option selected disabled>foo</option></select>",
            "{\"choice\":\"foo\"}",
            Some(("choice", "foo")),
            None,
        ),
    ];
    for (name, html, expected, value, option) in cases {
        let mut crawler = create_crawler(None, Some("http://example.com"), None);
        let html = format!(
            "{DOCTYPE}<html><body><form>{html}<button type=\"submit\">Send</button></form></body></html>"
        );
        crawler.add_html_content(html.as_bytes(), "UTF-8").unwrap();
        let values: PhpArray = value
            .iter()
            .map(|(name, value)| (Key::from(*name), Value::from(*value)))
            .collect();
        let form = crawler
            .filter("form")
            .unwrap()
            .form(Some(&values), None)
            .unwrap();

        assert_eq!(json(&form.get_values()), expected, "{name}");

        if let Some(option) = option {
            let entry = form.get("choice").unwrap();
            let choice = entry.as_field().and_then(FormField::as_choice).unwrap();
            assert_eq!(choice.available_option_values(), [option], "{name}");
        }
    }
}

/// `provideAmplifyingXmlContent()`.
#[test]
fn testAddXmlContentIgnoresAmplifyingDocuments() {
    let attributes = numbered(1..501, |i| format!("<!ATTLIST e a{i} CDATA \"v\">"));
    for (name, content) in [
        (
            "parameter entity",
            format!(
                "<!DOCTYPE r [<!ENTITY % a \"{}\">{}]><r/>",
                "<!--c-->".repeat(800),
                "%a;".repeat(2000)
            ),
        ),
        (
            "attribute defaults",
            format!("<!DOCTYPE r [{attributes}]><r>{}</r>", "<e/>".repeat(500)),
        ),
    ] {
        let mut crawler = create_crawler(None, None, None);
        crawler.add_xml_content(content.as_bytes(), "UTF-8");
        assert_eq!(crawler.count(), 0, "{name}");
    }
}

/// `mb_convert_encoding($s, 'UTF-16LE', 'UTF-8')`.
fn utf16le(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// `provideXmlContentWithoutMarkupDeclarations()`.
#[test]
fn testAddXmlContentLoadsDocumentsWithoutMarkupDeclarations() {
    for (name, content) in [
        (
            "document type without internal subset",
            b"<!DOCTYPE a SYSTEM \"a.dtd\"><a b=\"ok\"/>".to_vec(),
        ),
        (
            "declarations without document type",
            b"<a b=\"ok\"><![CDATA[<!ENTITY x \"xx\">]]></a>".to_vec(),
        ),
        (
            "ISO-8859-1",
            b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><!DOCTYPE a SYSTEM \"a.dtd\"><a b=\"ok\"/>".to_vec(),
        ),
        (
            "Shift_JIS",
            b"<?xml version=\"1.0\" encoding=\"Shift_JIS\"?><a b=\"ok\"/>".to_vec(),
        ),
        (
            "UTF-16",
            utf16le("<?xml version=\"1.0\" encoding=\"UTF-16\"?><!DOCTYPE a SYSTEM \"a.dtd\"><a b=\"ok\"/>"),
        ),
        (
            "UTF-8 with a byte order mark",
            b"\xEF\xBB\xBF<?xml version=\"1.0\" encoding=\"UTF-8\"?><a b=\"ok\"/>".to_vec(),
        ),
        (
            "ISO-2022-JP",
            b"<?xml version=\"1.0\" encoding=\"ISO-2022-JP\"?><a b=\"ok\">\x1B$B\x46\x7C\x4B\x5C\x1B(B</a>".to_vec(),
        ),
    ] {
        let mut crawler = create_crawler(None, None, None);
        crawler.add_xml_content(&content, "UTF-8");
        let a = crawler.filter_xpath("//a").unwrap();
        assert_eq!(a.attr("b", Some("not loaded")).unwrap().as_deref(), Some("ok"), "{name}");
    }
}

fn nodes(crawler: &Crawler) -> Vec<DomNode> {
    crawler.iter().cloned().collect()
}

#[test]
fn testAddingNodesPreservesIdentityAndOrder() {
    let doc = create_dom_document();
    let test = |doc: &DomDocument| doc.create_element("test").unwrap();
    let mut expected = vec![test(&doc), test(&doc), test(&doc)];
    let mut crawler = create_crawler(Some(expected.clone().into()), None, None);
    let reversed = expected.iter().rev().map(CrawlerInput::from).collect();
    crawler.add_nodes(reversed).unwrap();
    assert_eq!(nodes(&crawler), expected);

    let mut clone = crawler.clone();
    let node = test(&doc);
    clone.add_node(&node).unwrap();
    crawler.add_node(&node).unwrap();
    expected.push(node);
    assert_eq!(nodes(&crawler), expected);
    assert_eq!(nodes(&clone), expected);

    clone.clear();
    clone.add_node(&expected[0]).unwrap();
    assert_eq!(nodes(&clone), expected[..1]);
    assert_eq!(crawler.count(), 4);

    crawler.clear();
    let other = test(&create_dom_document());
    crawler.add_node(&other).unwrap();
    assert_eq!(nodes(&crawler), [other]);
}

#[test]
fn testAddNodeWithADocumentWithoutRootElement() {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_node(&DomDocument::new().node()).unwrap();

    assert_eq!(crawler.count(), 0);
}

fn xml_crawler(xml: &str) -> Crawler {
    let mut crawler = create_crawler(None, None, None);
    crawler.add_xml_content(xml.as_bytes(), "UTF-8");
    crawler
}

/// `$crawler->filterXPath($xpath)->extract(['_name'])`.
fn names(crawler: &Crawler, xpath: &str) -> Vec<String> {
    crawler
        .filter_xpath(xpath)
        .unwrap()
        .iter()
        .map(DomNode::node_name)
        .collect()
}

#[test]
fn testFilterXPathWithManuallyRegisteredNamespaceOverridingADiscoveredOne() {
    let mut crawler = xml_crawler("<r><a:b xmlns:a=\"urn:1\"/></r>");
    assert_eq!(names(&crawler, "//a:b"), ["a:b"]);

    crawler.register_namespace("a", "urn:2");
    assert_eq!(crawler.filter_xpath("//a:b").unwrap().count(), 0);
}

/// `provideNamespacesDeclaredMoreThanOnce()`.
#[test]
fn testFilterXPathWithNamespaceDeclaredMoreThanOnce() {
    for (name, xml, xpath, expected) in [
        (
            "last declaration",
            "<r><c xmlns:a=\"urn:1\"><a:b/></c><c xmlns:a=\"urn:2\"><a:d/></c></r>",
            "//a:*",
            &["a:d"][..],
        ),
        (
            "declaration in scope of the last element",
            "<r><c xmlns:a=\"urn:1\"><e xmlns:a=\"urn:2\"><a:d/></e><a:b/></c><f/></r>",
            "//a:*",
            &["a:b"],
        ),
        (
            "default namespace",
            "<r xmlns:x=\"urn:x\"><b xmlns=\"urn:1\"/><c xmlns=\"urn:2\"><d/></c></r>",
            "//default:*",
            &["c", "d"],
        ),
        (
            "default namespace in scope of the last element",
            "<r xmlns=\"urn:1\" xmlns:x=\"urn:x\"><c xmlns=\"urn:2\"><d/></c><b/></r>",
            "//default:*",
            &["r", "b"],
        ),
        (
            "xml prefix",
            "<r xmlns:a=\"urn:1\"><a:b xml:lang=\"en\"/></r>",
            "//*[@xml:lang]",
            &["a:b"],
        ),
    ] {
        assert_eq!(names(&xml_crawler(xml), xpath), expected, "{name}");
    }
}

/// `provideNamespacesInScopeOfTheContextNodes()`.
#[test]
fn testFilterXPathWithNamespacesInScopeOfTheContextNodes() {
    for (name, xml, xpath, expected) in [
        (
            "declaration in scope of each context node",
            "<r><c xmlns:a=\"urn:1\"><a:b/></c><c xmlns:a=\"urn:2\"><a:d/></c></r>",
            "//a:*",
            &["a:b", "a:d"][..],
        ),
        (
            "discovered declaration for the next context node",
            "<r><c xmlns:a=\"urn:1\"><a:b/></c><c><a:d xmlns:a=\"urn:2\"/></c></r>",
            "//a:*",
            &["a:b", "a:d"],
        ),
        (
            "default namespace",
            "<r xmlns:x=\"urn:x\"><c xmlns=\"urn:1\"><d/></c><c xmlns=\"urn:2\"><e/></c></r>",
            "//default:*",
            &["c", "e"],
        ),
        (
            "prefix of the default namespace",
            "<r xmlns=\"urn:1\" xmlns:default=\"urn:2\"><default:b/><c/></r>",
            "//default:*",
            &["default:b"],
        ),
        (
            "non-ASCII prefix",
            "<r><c xmlns:é=\"urn:1\"><é:b/></c><c xmlns:é=\"urn:2\"><é:d/></c></r>",
            "//é:*",
            &["é:b", "é:d"],
        ),
        (
            "declaration on the previous context node only",
            "<r xmlns:a=\"urn:1\"><c xmlns:a=\"urn:2\"><a:b/></c><c><a:d/></c></r>",
            "//a:*",
            &["a:b", "a:d"],
        ),
    ] {
        let children = xml_crawler(xml).children(None).unwrap();
        assert_eq!(names(&children, xpath), expected, "{name}");
    }
}

#[test]
fn testFilterXPathWithNamespacesInScopeOfContextNodesAtSeveralDepths() {
    let crawler = xml_crawler(
        "<r xmlns:a=\"urn:1\"><x xmlns:a=\"urn:2\"><c><a:b/></c><y><c><a:d/></c></y></x><c><a:e/></c><y><c><a:f/></c></y></r>",
    );

    let c = crawler.filter_xpath("//c").unwrap();
    assert_eq!(names(&c, "//a:*"), ["a:b", "a:d", "a:e", "a:f"]);
}

#[test]
fn testFilterXPathWithNamespaceOfAnAncestorDetachedFromItsDeclaration() {
    let crawler =
        xml_crawler("<r xmlns:a=\"urn:1\"><a:x><c><a:b/></c></a:x><a:d xmlns:a=\"urn:2\"/></r>");

    let c = crawler.filter_xpath("//c").unwrap();
    let c_node = c.get_node(0).unwrap().clone();
    let x = c_node.parent_node().unwrap();
    x.parent_node().unwrap().remove_child(&x).unwrap();

    assert_eq!(names(&c, "//a:*"), ["a:b"]);
    for nodes in [vec![x.clone(), c_node.clone()], vec![c_node, x]] {
        let crawler = create_crawler(Some(nodes.into()), None, None);
        assert_eq!(names(&crawler, "//a:*"), ["a:b"]);
    }
}

#[test]
fn testFilterXPathWithManuallyRegisteredNamespaceOverriddenByTheContextNode() {
    let mut crawler = xml_crawler(
        "<r><c xmlns:a=\"urn:1\"><a:b/></c><c><a:d xmlns:a=\"urn:2\"/><a:e xmlns:a=\"urn:3\"/></c></r>",
    );
    crawler.register_namespace("a", "urn:2");

    assert_eq!(names(&crawler, "//a:*"), ["a:d"]);
    assert_eq!(
        names(&crawler.children(None).unwrap(), "//a:*"),
        ["a:b", "a:d"]
    );
}

#[test]
fn testEvaluateWithNamespacesInScopeOfTheContextNodes() {
    let children =
        xml_crawler("<r><c xmlns:a=\"urn:1\"><a:b/></c><c><a:d xmlns:a=\"urn:2\"/></c><c/></r>")
            .children(None)
            .unwrap();

    let Evaluation::Values(values) = children.evaluate("name(.//a:*)").unwrap() else {
        panic!("strings")
    };
    assert_eq!(
        values,
        ["a:b", "a:d", ""].map(|name| XPathValue::String(name.to_owned()))
    );
}

fn declarations(count: usize) -> String {
    numbered(0..count, |i| format!(" xmlns:n{i}=\"urn:n{i}\""))
}

/// The time to parse the document, and its crawler.
fn timed_crawler(xml: &str) -> (Duration, Crawler) {
    let start = Instant::now();
    let crawler = xml_crawler(xml);
    (start.elapsed(), crawler)
}

fn assert_linear(start: Instant, parsing_time: Duration) {
    assert!(start.elapsed() < 10 * parsing_time + Duration::from_secs(1));
}

#[test]
fn testFilterXPathWithNamespaceInLinearTime() {
    let (parsing_time, crawler) = timed_crawler(&format!(
        "<feed xmlns=\"urn:feed\"{}><a:entry xmlns:a=\"urn:a\"/>{}</feed>",
        declarations(1000),
        "<entry/>".repeat(1000)
    ));

    let start = Instant::now();
    assert_eq!(names(&crawler, "//a:entry").len(), 1);
    assert_eq!(names(&crawler, "//default:feed").len(), 1);
    assert_linear(start, parsing_time);
}

#[test]
fn testFilterXPathWithManyNamespacesInScopeInLinearTime() {
    let (parsing_time, crawler) = timed_crawler(&format!(
        "<feed xmlns=\"urn:feed\"{}><a:entry xmlns:a=\"urn:a\"/>{}</feed>",
        declarations(2000),
        "<entry/>".repeat(1000)
    ));
    let entries = crawler.children(None).unwrap();

    let start = Instant::now();
    assert_eq!(names(&entries, "a:entry").len(), 1);
    let Evaluation::Crawler(all) = entries.evaluate("self::*").unwrap() else {
        panic!("a crawler")
    };
    assert_eq!(all.count(), 1001);
    assert_linear(start, parsing_time);
}

#[test]
fn testFilterXPathWithManyContextNodesUnderManyNamespacesInLinearTime() {
    let (parsing_time, crawler) = timed_crawler(&format!(
        "<feed{} xmlns:a=\"urn:a\"><entries xmlns=\"urn:entries\"><a:entry/><b:entry xmlns:b=\"urn:b\"/>{}</entries></feed>",
        declarations(10_000),
        "<entry/>".repeat(30_000)
    ));
    let entries = crawler.children(None).unwrap().children(None).unwrap();

    let start = Instant::now();
    assert_eq!(names(&entries, "a:entry").len(), 1);
    assert_eq!(names(&entries, "b:entry").len(), 1);
    assert_linear(start, parsing_time);
}

fn assert_undefined_prefix<T>(result: Result<T, Error>, name: &str) {
    assert_eq!(
        result.err(),
        Some(Error::InvalidArgument(
            "Could not find a namespace for the prefix: \"z\".".to_owned()
        )),
        "{name}"
    );
}

/// `provideQueriesWithAnUndefinedPrefix()`.
#[test]
fn testQueryWithAnUndefinedPrefix() {
    let crawler = create_test_crawler(None).filter_xpath("//ul").unwrap();

    assert_undefined_prefix(crawler.filter("z|li"), "filter");
    assert_undefined_prefix(crawler.filter_xpath("//z:li"), "filterXPath");
    assert_undefined_prefix(crawler.evaluate("count(//z:li)"), "evaluate");
    assert_undefined_prefix(crawler.matches("z|ul"), "matches");
    assert_undefined_prefix(crawler.closest("z|body"), "closest");
    assert_undefined_prefix(crawler.children(Some("z|li")), "children");
}

#[test]
fn testQueryWithAnUndefinedPrefixAfterDeclaredOnes() {
    assert_undefined_prefix(
        create_test_xml_crawler(None).filter_xpath("//media:group[@title=\"a:b\"]/z:aspectRatio"),
        "filterXPath",
    );
}

/// Upstream reports the expression PHP cannot evaluate as `add(false)`.
#[test]
fn filter_xpath_with_an_invalid_expression() {
    assert_eq!(
        create_test_crawler(None).filter_xpath("//[").err(),
        Some(Error::InvalidArgument(
            "Expecting a DOMNodeList or DOMNode instance, an array, a string, or null, but got \"bool\".".to_owned()
        ))
    );
}

#[test]
fn testFormSkipsSelectedDisabledOptionsOfMultipleSelect() {
    let mut crawler = create_crawler(None, Some("http://example.com"), None);
    crawler
        .add_html_content(
            format!("{DOCTYPE}<html><body><form><select name=\"choice[]\" multiple><option selected disabled>foo</option><optgroup disabled><option selected>bar</option></optgroup><option selected>baz</option><option>qux</option></select><button type=\"submit\">Send</button></form></body></html>").as_bytes(),
            "UTF-8",
        )
        .unwrap();
    let mut form = crawler.filter("form").unwrap().form(None, None).unwrap();

    let entry = form.get_mut("choice").unwrap();
    let choice = entry
        .as_field_mut()
        .and_then(FormField::as_choice_mut)
        .unwrap();
    assert_eq!(json_value(choice.get_value()), r#"["foo","bar","baz"]"#);
    assert_eq!(json(&form.get_php_values()), r#"{"choice":["baz"]}"#);

    form.offset_set("choice", &list(&["bar", "qux"])).unwrap();
    assert_eq!(json(&form.get_php_values()), r#"{"choice":["qux"]}"#);
}

#[test]
fn testMatchesClosestAndChildrenWithNamespacesInScopeOfADetachedRoot() {
    let mut crawler = xml_crawler("<r><c xmlns:a=\"urn:1\"><a:b><a:d/></a:b></c></r>");
    crawler.register_namespace("a", "urn:2");

    let find = |xpath: &str| crawler.filter_xpath(xpath).unwrap();
    let c = find("//c");
    let b = find("//*[local-name()=\"b\"]");
    let d = find("//*[local-name()=\"d\"]");
    let node = c.get_node(0).unwrap();
    node.parent_node().unwrap().remove_child(node).unwrap();

    assert!(b.matches("a|b").unwrap());
    let closest = d.closest("a|b").unwrap().unwrap();
    assert_eq!(closest.node_name().unwrap(), "a:b");
    let children = c.children(Some("a|b")).unwrap();
    assert_eq!(children.count(), 1);
    assert_eq!(children.node_name().unwrap(), "a:b");
}

#[test]
fn testMatchesWithManuallyRegisteredNamespaceAndNamespacesDeclaredOnTheRootElement() {
    let mut crawler = xml_crawler("<r xmlns:a=\"urn:1\"><a:b/><c xmlns:a=\"urn:2\"><a:b/></c></r>");
    crawler.register_namespace("a", "urn:2");

    let b = crawler.filter_xpath("//*[local-name()=\"b\"]").unwrap();

    assert!(!b.eq(0).matches("a|b").unwrap());
    assert!(b.eq(1).matches("a|b").unwrap());
}

#[test]
fn testClosestWithManyNamespacesInScopeOfADetachedRootInLinearTime() {
    let (parsing_time, crawler) = timed_crawler(&format!(
        "<r><c{}>{}</c></r>",
        declarations(4000),
        "<p/>".repeat(100)
    ));
    let paragraphs = crawler.filter_xpath("//p").unwrap();
    let c = crawler.filter_xpath("//c").unwrap();
    let node = c.get_node(0).unwrap();
    node.parent_node().unwrap().remove_child(node).unwrap();

    let start = Instant::now();
    let found = paragraphs.each(|p, _| p.closest("c").unwrap().is_some());
    assert_eq!(found, vec![true; 100]);
    assert_linear(start, parsing_time);
}

/// `mb_convert_encoding($s, 'UTF-32BE', 'UTF-8')`.
fn utf32be(s: &str) -> Vec<u8> {
    s.chars().flat_map(|c| u32::from(c).to_be_bytes()).collect()
}

/// `provideXmlContentWithMarkupDeclarations()`.
#[test]
fn testAddXmlContentIgnoresDocumentsWithMarkupDeclarationsBeforeLibxml212() {
    let entity = "<!DOCTYPE a [<!ENTITY x \"xx\">]><a>&x;</a>";
    let utf8 = |s: &str| s.as_bytes().to_vec();
    for (name, content) in [
        ("internal entity", utf8(entity)),
        (
            "parameter entity",
            utf8("<!DOCTYPE a [<!ENTITY % x \"<!-- c -->\"> %x;]><a/>"),
        ),
        (
            "attribute defaults",
            utf8("<!DOCTYPE a [<!ATTLIST b c CDATA \"d\">]><a><b/></a>"),
        ),
        (
            "UTF-16",
            utf16le(&format!("<?xml version=\"1.0\" encoding=\"UTF-16\"?>{entity}")),
        ),
        (
            "UTF-16 after the encoding declaration",
            [
                utf8("<?xml version=\"1.0\" encoding=\"UTF-16LE\""),
                utf16le(&format!("?>{entity}")),
            ]
            .concat(),
        ),
        (
            "UTF-32",
            utf32be(&format!("<?xml version=\"1.0\"?>{entity}")),
        ),
        (
            "ISO-2022-JP",
            utf8("<?xml version=\"1.0\" encoding=\"ISO-2022-JP\"?><!DOCTYPE a [<!ATT\x1B(BLIST b c CDATA \"d\">]><a><b/></a>"),
        ),
        (
            "ISO-2022-JP after a byte order mark",
            utf8("\u{FEFF}<?xml version=\"1.0\" encoding=\"ISO-2022-JP\"?><!DOCTYPE a [<!ENT\x1B(BITY x \"xx\">]><a>&x;</a>"),
        ),
        (
            "ISO-2022-KR",
            utf8("<?xml version=\"1.0\" encoding=\"ISO-2022-KR\"?>\x1B$)C<!DOCTYPE a [<!ENT\x0FITY x \"xx\">]><a>&x;</a>"),
        ),
        (
            "UTF-7",
            utf8("<?xml version=\"1.0\" encoding=\"UTF-7\"?>+ADwAIQ-DOCTYPE a +AFsAPAAh-ENTITY x +ACI-xx+ACIAPgBdAD4APA-a+AD4AJg-x+ADsAPA-/a+AD4-"),
        ),
        (
            "EBCDIC after the encoding declaration",
            [
                utf8("<?xml version=\"1.0\" encoding=\"IBM037\""),
                b"\x6F\x6E\x4C\x5A\xC4\xD6\xC3\xE3\xE8\xD7\xC5\x40\x81\x40\xBA\x4C\x5A\xC5\xD5\xE3\xC9\xE3\xE8\x40\xA7\x40\x7F\xA7\x7F\x6E\xBB\x6E\x4C\x81\x6E\x50\xA7\x5E\x4C\x61\x81\x6E".to_vec(),
            ]
            .concat(),
        ),
        (
            "EBCDIC",
            b"\x4C\x6F\xA7\x94\x93\x40\xA5\x85\x99\xA2\x89\x96\x95\x7E\x7F\xF1\x4B\xF0\x7F\x6F\x6E\x4C\x81\x61\x6E".to_vec(),
        ),
        (
            "contradicting encodings",
            [
                b"\xFF\xFE".to_vec(),
                utf16le("<?xml version=\"1.0\" encoding=\"UTF-16BE\"?><a/>"),
            ]
            .concat(),
        ),
    ] {
        let mut crawler = create_crawler(None, None, None);
        crawler.add_xml_content(&content, "UTF-8");
        assert_eq!(crawler.count(), 0, "{name}");
    }
}

/// `provideXmlContentWithByteOrderMarksInKeywords()`.
#[test]
fn testAddXmlContentDoesNotParseDocumentsWithByteOrderMarksInKeywordsBeforeLibxml212() {
    for (name, before, after) in [
        (
            "document type",
            "<!",
            "DOCTYPE a [<!ENTITY x \"xx\">]><a>&x;</a>",
        ),
        (
            "attribute list",
            "<!DOCTYPE a [<!",
            "ATTLIST b c CDATA \"d\">]><a><b/></a>",
        ),
        (
            "entity",
            "<?xml version=\"1.0\"?><!DOCTYPE a [<!ENT",
            "ITY x \"xx\">]><a>&x;</a>",
        ),
    ] {
        libxml_clear_errors();
        let mut crawler = create_crawler(None, None, None);
        let content = [utf32be(before), b"\0\0\xFE\xFF".to_vec(), utf32be(after)].concat();
        crawler.add_xml_content(&content, "UTF-8");
        assert_eq!(crawler.count(), 0, "{name}");
        assert!(libxml_get_errors().is_empty(), "{name}");
    }
}

#[test]
fn testAddHtmlContentWithUnclosedFormattingElements() {
    let bold: Vec<String> = (0..400).map(|i| format!("<b id={i}>")).collect();
    let html = format!("<p>{}{}", bold.concat(), "<p>x".repeat(1000));
    let utf16: Vec<u8> = html.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let jis = html.replace("<b", "<\x1B(Bb");

    let mut crawler = create_crawler(None, None, None);
    crawler.add_html_content(html.as_bytes(), "UTF-8").unwrap();
    assert_eq!(crawler.filter_xpath("//b").unwrap().count(), 400);

    let mut crawler = create_crawler(None, None, None);
    crawler.add_html_content(&utf16, "UTF-16LE").unwrap();
    assert_eq!(crawler.filter_xpath("//b").unwrap().count(), 400);

    let mut crawler = create_crawler(None, None, None);
    let content = format!("<meta charset=\"ISO-2022-JP\">{jis}");
    crawler.add_content(content.as_bytes(), None).unwrap();
    assert_eq!(crawler.filter_xpath("//b").unwrap().count(), 400);
}

#[test]
fn testAddHtmlContentKeepsFormattingElements() {
    for (content, expected) in [
        (
            r#"<p><B class="a"><i title="<b>x</b>">y</i></B> <A href="/"><u>z</u></a><textarea><b></textarea><!-- <b> --><script>"</b>"</script></p>"#,
            r#"<b class="a"><i title="&lt;b&gt;x&lt;/b&gt;">y</i></b> <a href="/"><u>z</u></a><textarea>&lt;b&gt;</textarea><!-- <b> --><script>"</b>"</script>"#,
        ),
        (
            r#"<p><a href="1">x<a href="2">y</a>"#,
            r#"<a href="1">x</a><a href="2">y</a>"#,
        ),
        ("<p><b c</strong></p>", r#"<b strong=""></b>"#),
    ] {
        let mut crawler = create_crawler(None, None, None);
        crawler
            .add_html_content(content.as_bytes(), "UTF-8")
            .unwrap();
        let paragraph = crawler.filter_xpath("//p").unwrap();
        assert_eq!(paragraph.html(None).unwrap(), expected);
    }
}

#[test]
fn testFilterXPathWithCustomDefaultNamespaceInSubCrawler() {
    let mut crawler = create_test_xml_crawler(None);
    crawler.set_default_namespace_prefix("x");

    let children = crawler.children(None).unwrap();
    assert_eq!(
        text(&children.filter_xpath("//x:id").unwrap()),
        "tag:youtube.com,2008:video:kgZRZmEc9j4"
    );
    assert_eq!(crawler.filter_xpath("//x:entry").unwrap().count(), 1);
}

#[test]
fn testFilterXPathWithCustomDefaultNamespaceSetAfterAQuery() {
    let mut crawler = create_test_xml_crawler(None);
    assert!(crawler.filter_xpath("//x:entry").is_err());

    crawler.set_default_namespace_prefix("x");
    assert_eq!(crawler.filter_xpath("//x:entry").unwrap().count(), 1);
}
