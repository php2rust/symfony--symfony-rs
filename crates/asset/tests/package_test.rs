//! Port of PackageTest.php.
//!
//! Upstream: symfony/asset Tests/PackageTest.php

use std::sync::Arc;

use php2rs_rustfony_asset::version_strategy::{
    EmptyVersionStrategy, StaticVersionStrategy, VersionStrategyInterface,
};
use php2rs_rustfony_asset::{Package, PackageInterface};

use crate::common::{TestResult, s};

/// `getConfigs()`: (version, format, path, expected).
const CONFIGS: [(Option<&str>, &str, &str, &str); 11] = [
    (
        Some("v1"),
        "",
        "http://example.com/foo",
        "http://example.com/foo",
    ),
    (
        Some("v1"),
        "",
        "https://example.com/foo",
        "https://example.com/foo",
    ),
    (Some("v1"), "", "//example.com/foo", "//example.com/foo"),
    (Some("v1"), "", "/foo", "/foo?v1"),
    (Some("v1"), "", "foo", "foo?v1"),
    (None, "", "/foo", "/foo"),
    (None, "", "foo", "foo"),
    (Some("v1"), "version-%2$s/%1$s", "/foo", "/version-v1/foo"),
    (Some("v1"), "version-%2$s/%1$s", "foo", "version-v1/foo"),
    (Some("v1"), "version-%2$s/%1$s", "foo/", "version-v1/foo/"),
    (Some("v1"), "version-%2$s/%1$s", "/foo/", "/version-v1/foo/"),
];

#[test]
fn testGetUrl() -> TestResult {
    for (version, format, path, expected) in CONFIGS {
        let strategy: Arc<dyn VersionStrategyInterface> = match version {
            Some(version) => Arc::new(StaticVersionStrategy::new(version, Some(format.as_bytes()))),
            None => Arc::new(EmptyVersionStrategy),
        };
        let package = Package::new(strategy, None);
        assert_eq!(s(&package.get_url(path.as_bytes())?), expected, "{path}");
    }
    Ok(())
}

#[test]
fn testGetVersion() -> TestResult {
    let package = Package::new(Arc::new(StaticVersionStrategy::new("v1", None)), None);
    assert_eq!(s(&package.get_version(b"/foo")?), "v1");
    Ok(())
}
