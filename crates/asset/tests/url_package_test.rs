//! Port of UrlPackageTest.php.
//!
//! Upstream passes a string or an array of base URLs; a string is a
//! one-element list here (`(array) $baseUrls`).
//!
//! Upstream: symfony/asset Tests/UrlPackageTest.php

use std::sync::Arc;

use php2rs_rustfony_asset::version_strategy::{EmptyVersionStrategy, StaticVersionStrategy};
use php2rs_rustfony_asset::{Class, PackageInterface, UrlPackage};

use crate::common::{StubContext, StubVersionStrategy, TestResult, s};

fn urls<'a>(base_urls: &[&'a str]) -> Vec<&'a [u8]> {
    base_urls.iter().map(|url| url.as_bytes()).collect()
}

/// `getConfigs()`: (baseUrls, format, path, expected).
const CONFIGS: [(&[&str], &str, &str, &str); 26] = [
    (
        &["http://example.net"],
        "",
        "http://example.com/foo",
        "http://example.com/foo",
    ),
    (
        &["http://example.net"],
        "",
        "https://example.com/foo",
        "https://example.com/foo",
    ),
    (
        &["http://example.net"],
        "",
        "//example.com/foo",
        "//example.com/foo",
    ),
    (
        &["file:///example/net"],
        "",
        "file:///example/com/foo",
        "file:///example/com/foo",
    ),
    (
        &["ftp://example.net"],
        "",
        "ftp://example.com",
        "ftp://example.com",
    ),
    (
        &["http://example.net"],
        "",
        "data:image/svg+xml;base64,PHN2Zy8+",
        "data:image/svg+xml;base64,PHN2Zy8+",
    ),
    (
        &["http://example.com"],
        "",
        "/foo",
        "http://example.com/foo?v1",
    ),
    (
        &["http://example.com"],
        "",
        "foo",
        "http://example.com/foo?v1",
    ),
    (&["http://example.com"], "%s", "", "http://example.com"),
    (&["http://example.com"], "%s", "0", "http://example.com/0"),
    (
        &["https://cdn.example.com"],
        "%2$s/%1$s",
        "thumbnail?src=https://example.com/photo.jpg",
        "https://cdn.example.com/v1/thumbnail?src=https://example.com/photo.jpg",
    ),
    (
        &["http://example.com/"],
        "",
        "foo",
        "http://example.com/foo?v1",
    ),
    (
        &["http://example.com/foo"],
        "",
        "foo",
        "http://example.com/foo/foo?v1",
    ),
    (
        &["http://example.com/foo/"],
        "",
        "foo",
        "http://example.com/foo/foo?v1",
    ),
    (
        &["file:///example/com/foo/"],
        "",
        "foo",
        "file:///example/com/foo/foo?v1",
    ),
    (
        &["http://example.com"],
        "",
        "/foo",
        "http://example.com/foo?v1",
    ),
    (
        &["http://example.com", "http://example.net"],
        "",
        "/foo",
        "http://example.net/foo?v1",
    ),
    (
        &["http://example.com", "http://example.net"],
        "",
        "/fooa",
        "http://example.com/fooa?v1",
    ),
    (
        &["file:///example/com", "file:///example/net"],
        "",
        "/foo",
        "file:///example/net/foo?v1",
    ),
    (
        &["ftp://example.com", "ftp://example.net"],
        "",
        "/fooa",
        "ftp://example.com/fooa?v1",
    ),
    (
        &["http://example.com"],
        "version-%2$s/%1$s",
        "/foo",
        "http://example.com/version-v1/foo",
    ),
    (
        &["http://example.com"],
        "version-%2$s/%1$s",
        "foo",
        "http://example.com/version-v1/foo",
    ),
    (
        &["http://example.com"],
        "version-%2$s/%1$s",
        "foo/",
        "http://example.com/version-v1/foo/",
    ),
    (
        &["http://example.com"],
        "version-%2$s/%1$s",
        "/foo/",
        "http://example.com/version-v1/foo/",
    ),
    (
        &["file:///example/com"],
        "version-%2$s/%1$s",
        "/foo/",
        "file:///example/com/version-v1/foo/",
    ),
    (
        &["ftp://example.com"],
        "version-%2$s/%1$s",
        "/foo/",
        "ftp://example.com/version-v1/foo/",
    ),
];

#[test]
fn testGetUrl() -> TestResult {
    for (base_urls, format, path, expected) in CONFIGS {
        let package = UrlPackage::new(
            &urls(base_urls),
            Arc::new(StaticVersionStrategy::new("v1", Some(format.as_bytes()))),
            None,
        )?;
        assert_eq!(
            s(&package.get_url(path.as_bytes())?),
            expected,
            "{base_urls:?} {path}"
        );
    }
    Ok(())
}

/// `getContextConfigs()`: (secure, baseUrls, format, path, expected).
const CONTEXT_CONFIGS: [(bool, &[&str], &str, &str, &str); 11] = [
    (
        false,
        &["http://example.com"],
        "",
        "foo",
        "http://example.com/foo?v1",
    ),
    (
        false,
        &["http://example.com"],
        "",
        "foo",
        "http://example.com/foo?v1",
    ),
    (
        false,
        &["http://example.com", "https://example.com"],
        "",
        "foo",
        "https://example.com/foo?v1",
    ),
    (
        false,
        &["http://example.com", "https://example.com"],
        "",
        "fooa",
        "http://example.com/fooa?v1",
    ),
    (
        false,
        &["http://example.com/bar"],
        "",
        "foo",
        "http://example.com/bar/foo?v1",
    ),
    (
        false,
        &["http://example.com/bar/"],
        "",
        "foo",
        "http://example.com/bar/foo?v1",
    ),
    (
        false,
        &["//example.com/bar/"],
        "",
        "foo",
        "//example.com/bar/foo?v1",
    ),
    (
        true,
        &["http://example.com"],
        "",
        "foo",
        "http://example.com/foo?v1",
    ),
    (
        true,
        &["http://example.com", "https://example.com"],
        "",
        "foo",
        "https://example.com/foo?v1",
    ),
    (
        true,
        &["", "https://example.com"],
        "",
        "foo",
        "https://example.com/foo?v1",
    ),
    (true, &["", "https://example.com"], "", "bar", "/bar?v1"),
];

#[test]
fn testGetUrlWithContext() -> TestResult {
    for (secure, base_urls, format, path, expected) in CONTEXT_CONFIGS {
        let package = UrlPackage::new(
            &urls(base_urls),
            Arc::new(StaticVersionStrategy::new("v1", Some(format.as_bytes()))),
            Some(Arc::new(StubContext {
                base_path: "",
                secure,
            })),
        )?;

        assert_eq!(
            s(&package.get_url(path.as_bytes())?),
            expected,
            "{secure} {base_urls:?} {path}"
        );
    }
    Ok(())
}

#[test]
fn testVersionStrategyGivesAbsoluteURL() -> TestResult {
    let version_strategy = StubVersionStrategy("https://cdn.com/bar/main.css");
    let package = UrlPackage::new(&[b"https://example.com"], Arc::new(version_strategy), None)?;

    assert_eq!(
        s(&package.get_url(b"main.css")?),
        "https://cdn.com/bar/main.css"
    );
    Ok(())
}

#[test]
fn testFragmentDoesNotChangeTheBaseUrl() -> TestResult {
    let package = UrlPackage::new(
        &urls(&[
            "https://a.example",
            "https://b.example",
            "https://c.example",
        ]),
        Arc::new(StaticVersionStrategy::new("v1", None)),
        None,
    )?;

    for (path, expected) in [
        ("icons.svg", "https://a.example/icons.svg?v1"),
        ("icons.svg#a", "https://a.example/icons.svg?v1#a"),
        ("icons.svg#c", "https://a.example/icons.svg?v1#c"),
    ] {
        assert_eq!(s(&package.get_url(path.as_bytes())?), expected);
    }
    assert_eq!(
        s(&package.get_base_url(b"icons.svg#c")),
        "https://a.example"
    );
    Ok(())
}

#[test]
fn testNoBaseUrls() {
    let error = UrlPackage::new(&[], Arc::new(EmptyVersionStrategy), None).err();
    assert!(error.is_some_and(|e| e.class() == Class::Logic));
}

#[test]
fn testWrongBaseUrl() {
    // getWrongBaseUrlConfig()
    for base_urls in ["not-a-url", "not-a-url-with-query?query=://"] {
        let error = UrlPackage::new(
            &[base_urls.as_bytes()],
            Arc::new(EmptyVersionStrategy),
            None,
        )
        .err();
        assert!(
            error.is_some_and(|e| e.class() == Class::InvalidArgument),
            "{base_urls}"
        );
    }
}
