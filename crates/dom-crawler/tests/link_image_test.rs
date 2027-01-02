//! Port of Symfony\Component\DomCrawler\Tests\LinkTest.php,
//! ImageTest.php and UriResolverTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Tests/LinkTest.php Tests/ImageTest.php Tests/UriResolverTest.php

use php2rs_rustfony_dom_crawler::dom::DomDocument;
use php2rs_rustfony_dom_crawler::{Error, Image, Link, UriElement, UriResolver};

fn load_html(html: &str) -> DomDocument {
    let dom = DomDocument::new();
    assert!(dom.load_html(html.as_bytes()));
    dom
}

const GET_URI_TESTS: [(&str, &str, &str); 44] = [
    ("/foo", "http://localhost/bar/foo/", "http://localhost/foo"),
    ("/foo", "http://localhost/bar/foo", "http://localhost/foo"),
    (
        "\n            /foo",
        "http://localhost/bar/foo/",
        "http://localhost/foo",
    ),
    (
        "/foo\n            ",
        "http://localhost/bar/foo",
        "http://localhost/foo",
    ),
    (
        "foo",
        "http://localhost/bar/foo/",
        "http://localhost/bar/foo/foo",
    ),
    (
        "foo",
        "http://localhost/bar/foo",
        "http://localhost/bar/foo",
    ),
    ("", "http://localhost/bar/", "http://localhost/bar/"),
    ("#", "http://localhost/bar/", "http://localhost/bar/#"),
    (
        "#bar",
        "http://localhost/bar?a=b",
        "http://localhost/bar?a=b#bar",
    ),
    (
        "#bar",
        "http://localhost/bar/#foo",
        "http://localhost/bar/#bar",
    ),
    (
        "?a=b",
        "http://localhost/bar#foo",
        "http://localhost/bar?a=b",
    ),
    ("?a=b", "http://localhost/bar/", "http://localhost/bar/?a=b"),
    (
        "http://login.foo.com/foo",
        "http://localhost/bar/",
        "http://login.foo.com/foo",
    ),
    (
        "https://login.foo.com/foo",
        "https://localhost/bar/",
        "https://login.foo.com/foo",
    ),
    (
        "mailto:foo@bar.com",
        "http://localhost/foo",
        "mailto:foo@bar.com",
    ),
    // tests schema relative URL (issue #7169)
    (
        "//login.foo.com/foo",
        "http://localhost/bar/",
        "http://login.foo.com/foo",
    ),
    (
        "//login.foo.com/foo",
        "https://localhost/bar/",
        "https://login.foo.com/foo",
    ),
    ("?foo=2", "http://localhost?foo=1", "http://localhost?foo=2"),
    (
        "?foo=2",
        "http://localhost/?foo=1",
        "http://localhost/?foo=2",
    ),
    (
        "?foo=2",
        "http://localhost/bar?foo=1",
        "http://localhost/bar?foo=2",
    ),
    (
        "?foo=2",
        "http://localhost/bar/?foo=1",
        "http://localhost/bar/?foo=2",
    ),
    ("?bar=2", "http://localhost?foo=1", "http://localhost?bar=2"),
    (
        "foo",
        "http://login.foo.com/bar/baz?/query/string",
        "http://login.foo.com/bar/foo",
    ),
    (
        ".",
        "http://localhost/foo/bar/baz",
        "http://localhost/foo/bar/",
    ),
    (
        "./",
        "http://localhost/foo/bar/baz",
        "http://localhost/foo/bar/",
    ),
    (
        "./foo",
        "http://localhost/foo/bar/baz",
        "http://localhost/foo/bar/foo",
    ),
    (
        "..",
        "http://localhost/foo/bar/baz",
        "http://localhost/foo/",
    ),
    (
        "../",
        "http://localhost/foo/bar/baz",
        "http://localhost/foo/",
    ),
    (
        "../foo",
        "http://localhost/foo/bar/baz",
        "http://localhost/foo/foo",
    ),
    ("../..", "http://localhost/foo/bar/baz", "http://localhost/"),
    (
        "../../",
        "http://localhost/foo/bar/baz",
        "http://localhost/",
    ),
    (
        "../../foo",
        "http://localhost/foo/bar/baz",
        "http://localhost/foo",
    ),
    (
        "../../foo",
        "http://localhost/bar/foo/",
        "http://localhost/foo",
    ),
    (
        "../bar/../../foo",
        "http://localhost/bar/foo/",
        "http://localhost/foo",
    ),
    (
        "../bar/./../../foo",
        "http://localhost/bar/foo/",
        "http://localhost/foo",
    ),
    ("../../", "http://localhost/", "http://localhost/"),
    ("../../", "http://localhost", "http://localhost/"),
    ("/foo", "http://localhost?bar=1", "http://localhost/foo"),
    ("/foo", "http://localhost#bar", "http://localhost/foo"),
    ("/foo", "file:///", "file:///foo"),
    ("/foo", "file:///bar/baz", "file:///foo"),
    ("foo", "file:///", "file:///foo"),
    ("foo", "file:///bar/baz", "file:///bar/foo"),
    ("foo", "http://localhost?bar=1", "http://localhost/foo"),
];

// LinkTest

#[test]
fn LinkTest_testConstructorWithANonATag() {
    let dom = load_html("<html><div><div></html>");
    let div = dom.get_elements_by_tag_name("div").remove(0);
    assert!(matches!(
        Link::new(div, Some("http://www.example.com/"), Some("GET")),
        Err(Error::Logic(_))
    ));
}

#[test]
fn LinkTest_testBaseUriIsOptionalWhenLinkUrlIsAbsolute() {
    let dom = load_html("<html><a href=\"https://example.com/foo\">foo</a></html>");
    let link = Link::new(
        dom.get_elements_by_tag_name("a").remove(0),
        None,
        Some("GET"),
    )
    .unwrap();
    assert_eq!(link.get_uri().unwrap(), "https://example.com/foo");
}

#[test]
fn LinkTest_testAbsoluteBaseUriIsMandatoryWhenLinkUrlIsRelative() {
    let dom = load_html("<html><a href=\"/foo\">foo</a></html>");
    let link = Link::new(
        dom.get_elements_by_tag_name("a").remove(0),
        Some("example.com"),
        Some("GET"),
    );
    assert!(matches!(link, Err(Error::InvalidArgument(_))));
}

#[test]
fn LinkTest_testGetNode() {
    let dom = load_html("<html><a href=\"/foo\">foo</a></html>");
    let node = dom.get_elements_by_tag_name("a").remove(0);
    let link = Link::new(node.clone(), Some("http://example.com/"), Some("GET")).unwrap();
    assert_eq!(link.get_node(), &node);
}

#[test]
fn LinkTest_testGetMethod() {
    let dom = load_html("<html><a href=\"/foo\">foo</a></html>");
    let node = dom.get_elements_by_tag_name("a").remove(0);
    let link = Link::new(node.clone(), Some("http://example.com/"), Some("GET")).unwrap();
    assert_eq!(link.get_method(), "GET");
    let link = Link::new(node, Some("http://example.com/"), Some("post")).unwrap();
    assert_eq!(link.get_method(), "POST");
}

/// The cases of `getGetUriTests()` (the last one is `UriResolverTest`'s).
fn link_cases() -> &'static [(&'static str, &'static str, &'static str)] {
    &GET_URI_TESTS[..43]
}

#[test]
fn LinkTest_testGetUri() {
    for (url, current_uri, expected) in link_cases() {
        let dom = load_html(&format!("<html><a href=\"{url}\">foo</a></html>"));
        let link = Link::new(
            dom.get_elements_by_tag_name("a").remove(0),
            Some(current_uri),
            Some("GET"),
        )
        .unwrap();
        assert_eq!(link.get_uri().unwrap(), *expected, "{url:?} {current_uri}");
    }
}

#[test]
fn LinkTest_testGetUriOnArea() {
    for (url, current_uri, expected) in link_cases() {
        let dom = load_html(&format!("<html><map><area href=\"{url}\" /></map></html>"));
        let link = Link::new(
            dom.get_elements_by_tag_name("area").remove(0),
            Some(current_uri),
            Some("GET"),
        )
        .unwrap();
        assert_eq!(link.get_uri().unwrap(), *expected, "{url:?} {current_uri}");
    }
}

#[test]
fn LinkTest_testGetUriOnLink() {
    for (url, current_uri, expected) in link_cases() {
        let dom = load_html(&format!(
            "<html><head><link href=\"{url}\" /></head></html>"
        ));
        let link = Link::new(
            dom.get_elements_by_tag_name("link").remove(0),
            Some(current_uri),
            Some("GET"),
        )
        .unwrap();
        assert_eq!(link.get_uri().unwrap(), *expected, "{url:?} {current_uri}");
    }
}

// ImageTest

#[test]
fn ImageTest_testConstructorWithANonImgTag() {
    let dom = load_html("<html><div><div></html>");
    assert!(matches!(
        Image::new(
            dom.get_elements_by_tag_name("div").remove(0),
            Some("http://www.example.com/")
        ),
        Err(Error::Logic(_))
    ));
}

#[test]
fn ImageTest_testBaseUriIsOptionalWhenImageUrlIsAbsolute() {
    let dom = load_html("<html><img alt=\"foo\" src=\"https://example.com/foo\" /></html>");
    let image = Image::new(dom.get_elements_by_tag_name("img").remove(0), None).unwrap();
    assert_eq!(image.get_uri().unwrap(), "https://example.com/foo");
}

#[test]
fn ImageTest_testAbsoluteBaseUriIsMandatoryWhenImageUrlIsRelative() {
    let dom = load_html("<html><img alt=\"foo\" src=\"/foo\" /></html>");
    assert!(matches!(
        Image::new(
            dom.get_elements_by_tag_name("img").remove(0),
            Some("example.com")
        ),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn ImageTest_testGetUri() {
    for (url, current_uri, expected) in [
        (
            "/foo.png",
            "http://localhost/bar/foo/",
            "http://localhost/foo.png",
        ),
        (
            "foo.png",
            "http://localhost/bar/foo/",
            "http://localhost/bar/foo/foo.png",
        ),
    ] {
        let dom = load_html(&format!("<html><img alt=\"foo\" src=\"{url}\" /></html>"));
        let image = Image::new(
            dom.get_elements_by_tag_name("img").remove(0),
            Some(current_uri),
        )
        .unwrap();
        assert_eq!(image.get_uri().unwrap(), expected);
    }
}

// UriResolverTest

#[test]
fn UriResolverTest_testResolver() {
    let extra = [
        ("foo", "http://localhost#bar", "http://localhost/foo"),
        ("http://", "http://localhost", "http://"),
        ("/foo:123", "http://localhost", "http://localhost/foo:123"),
        ("foo:123", "http://localhost/", "foo:123"),
        (
            "foo/bar:1/baz",
            "http://localhost/",
            "http://localhost/foo/bar:1/baz",
        ),
        ("//", "https://localhost/bar/", "//"),
        ("//?q=1", "https://localhost/bar/", "//?q=1"),
        (
            "/foo/bar:123/baz",
            "http://localhost/",
            "http://localhost/foo/bar:123/baz",
        ),
        (
            "/foo:65536/bar",
            "http://localhost/",
            "http://localhost/foo:65536/bar",
        ),
        (
            "foo/bar:65536/baz",
            "http://localhost/",
            "http://localhost/foo/bar:65536/baz",
        ),
        (
            "bar",
            "http://localhost/foo/bar:123/baz",
            "http://localhost/foo/bar:123/bar",
        ),
        ("foo:123/bar", "http://localhost/", "foo:123/bar"),
        ("1foo:bar", "http://localhost/", "http://localhost/1foo:bar"),
    ];
    let fixed = [
        ("", "http://localhost/bar#foo", "http://localhost/bar"),
        (
            "",
            "http://localhost/bar?a=b#foo",
            "http://localhost/bar?a=b",
        ),
        ("0", "http://a/b/c/d;p?q", "http://a/b/c/0"),
        (" 0 ", "http://a/b/c/d;p?q", "http://a/b/c/0"),
        ("/./g", "http://a/b/c/d;p?q", "http://a/g"),
        ("/../g", "http://a/b/c/d;p?q", "http://a/g"),
        ("/..//g", "http://a/b/c/d;p?q", "http://a//g"),
        ("../../..//g", "http://a/b/c/d;p?q", "http://a//g"),
        ("g.", "http://a/b/c/d;p?q", "http://a/b/c/g."),
        ("g..", "http://a/b/c/d;p?q", "http://a/b/c/g.."),
        ("g?y/./x", "http://a/b/c/d;p?q", "http://a/b/c/g?y/./x"),
        ("g?y/../x", "http://a/b/c/d;p?q", "http://a/b/c/g?y/../x"),
        ("g#s/./x", "http://a/b/c/d;p?q", "http://a/b/c/g#s/./x"),
        ("g#s/../x", "http://a/b/c/d;p?q", "http://a/b/c/g#s/../x"),
        (
            "download?file=docs/../readme.txt",
            "http://localhost/foo/bar",
            "http://localhost/foo/download?file=docs/../readme.txt",
        ),
        (
            "foo",
            "http://localhost/bar/baz\n",
            "http://localhost/bar/foo",
        ),
        ("/foo", "http://localhost/bar\n", "http://localhost/foo"),
        (
            "//login.foo.com/foo",
            "http://localhost/bar\n",
            "http://login.foo.com/foo",
        ),
    ];
    for (uri, base_uri, expected) in GET_URI_TESTS.iter().chain(&extra).chain(&fixed) {
        assert_eq!(
            UriResolver::resolve(uri, Some(base_uri)).unwrap(),
            *expected,
            "{uri:?} {base_uri}"
        );
    }
}
