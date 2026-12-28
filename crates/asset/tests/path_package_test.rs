//! Port of PathPackageTest.php.
//!
//! Upstream: symfony/asset Tests/PathPackageTest.php

use std::sync::Arc;

use php2rs_rustfony_asset::version_strategy::StaticVersionStrategy;
use php2rs_rustfony_asset::{PackageInterface, PathPackage};

use crate::common::{StubContext, StubVersionStrategy, TestResult, s};

/// The `data:` URL of `getConfigs()`.
const SVG: &str = "data:image/svg+xml,%3Csvg%20xmlns=%22http://www.w3.org/2000/svg%22/%3E";

/// `getConfigs()`: (basePath, format, path, expected).
const CONFIGS: [(&str, &str, &str, &str); 16] = [
    (
        "/foo",
        "",
        "http://example.com/foo",
        "http://example.com/foo",
    ),
    (
        "/foo",
        "",
        "https://example.com/foo",
        "https://example.com/foo",
    ),
    ("/foo", "", "//example.com/foo", "//example.com/foo"),
    ("/foo", "", SVG, SVG),
    ("", "", "/foo", "/foo?v1"),
    ("/foo", "", "/bar", "/bar?v1"),
    ("/foo", "", "bar", "/foo/bar?v1"),
    (
        "/media",
        "%s",
        "thumbnail?src=https://example.com/photo.jpg",
        "/media/thumbnail?src=https://example.com/photo.jpg",
    ),
    ("foo", "", "bar", "/foo/bar?v1"),
    ("0", "", "bar", "/0/bar?v1"),
    ("foo/", "", "bar", "/foo/bar?v1"),
    ("/foo/", "", "bar", "/foo/bar?v1"),
    ("/foo", "version-%2$s/%1$s", "/bar", "/version-v1/bar"),
    ("/foo", "version-%2$s/%1$s", "bar", "/foo/version-v1/bar"),
    ("/foo", "version-%2$s/%1$s", "bar/", "/foo/version-v1/bar/"),
    ("/foo", "version-%2$s/%1$s", "/bar/", "/version-v1/bar/"),
];

#[test]
fn testGetUrl() -> TestResult {
    for (base_path, format, path, expected) in CONFIGS {
        let package = PathPackage::new(
            base_path.as_bytes(),
            Arc::new(StaticVersionStrategy::new("v1", Some(format.as_bytes()))),
            None,
        );
        assert_eq!(
            s(&package.get_url(path.as_bytes())?),
            expected,
            "{base_path} {path}"
        );
    }
    Ok(())
}

/// `getContextConfigs()`: (basePathRequest, basePath, format, path,
/// expected).
const CONTEXT_CONFIGS: [(&str, &str, &str, &str, &str); 10] = [
    ("", "/foo", "", "/baz", "/baz?v1"),
    ("", "/foo", "", "baz", "/foo/baz?v1"),
    ("", "foo", "", "baz", "/foo/baz?v1"),
    ("", "foo/", "", "baz", "/foo/baz?v1"),
    ("", "/foo/", "", "baz", "/foo/baz?v1"),
    ("/bar", "/foo", "", "/baz", "/baz?v1"),
    ("/bar", "/foo", "", "baz", "/bar/foo/baz?v1"),
    ("/bar", "foo", "", "baz", "/bar/foo/baz?v1"),
    ("/bar", "foo/", "", "baz", "/bar/foo/baz?v1"),
    ("/bar", "/foo/", "", "baz", "/bar/foo/baz?v1"),
];

#[test]
fn testGetUrlWithContext() -> TestResult {
    for (base_path_request, base_path, format, path, expected) in CONTEXT_CONFIGS {
        let package = PathPackage::new(
            base_path.as_bytes(),
            Arc::new(StaticVersionStrategy::new("v1", Some(format.as_bytes()))),
            Some(Arc::new(StubContext {
                base_path: base_path_request,
                secure: false,
            })),
        );

        assert_eq!(
            s(&package.get_url(path.as_bytes())?),
            expected,
            "{base_path_request} {base_path} {path}"
        );
    }
    Ok(())
}

#[test]
fn testVersionStrategyGivesAbsoluteURL() -> TestResult {
    let version_strategy = StubVersionStrategy("https://cdn.com/bar/main.css");
    let package = PathPackage::new(
        b"/subdirectory",
        Arc::new(version_strategy),
        Some(Arc::new(StubContext {
            base_path: "/bar",
            secure: false,
        })),
    );

    assert_eq!(
        s(&package.get_url(b"main.css")?),
        "https://cdn.com/bar/main.css"
    );
    Ok(())
}
