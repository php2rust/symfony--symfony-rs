//! Port of VersionStrategy/StaticVersionStrategyTest.php.
//!
//! Upstream computes the expected value with PHP's `sprintf()`; the
//! values here are what it gives.
//!
//! Upstream: symfony/asset Tests/VersionStrategy/StaticVersionStrategyTest.php

use php2rs_rustfony_asset::version_strategy::{StaticVersionStrategy, VersionStrategyInterface};

use crate::common::{TestResult, s};

#[test]
fn testGetVersion() -> TestResult {
    let version = "v1";
    let path = b"test-path";
    let static_version_strategy = StaticVersionStrategy::new(version, None);
    assert_eq!(s(&static_version_strategy.get_version(path)?), version);
    Ok(())
}

#[test]
fn testApplyVersion() -> TestResult {
    // (path, version, format, sprintf($format ?: '%s?%s', $path, $version))
    let configs: [(&str, &str, Option<&str>, &str); 2] = [
        ("test-path", "v1", None, "test-path?v1"),
        ("test-path", "v2", Some("%s?test%s"), "test-path?testv2"),
    ];
    for (path, version, format, formatted) in configs {
        let static_version_strategy =
            StaticVersionStrategy::new(version, format.map(str::as_bytes));
        assert_eq!(
            s(&static_version_strategy.apply_version(path.as_bytes())?),
            formatted
        );
    }
    Ok(())
}

fn assert_versions(configs: &[(&str, Option<&str>, &str)]) -> TestResult {
    for (path, format, expected) in configs {
        let strategy = StaticVersionStrategy::new("v1", format.map(str::as_bytes));
        assert_eq!(s(&strategy.apply_version(path.as_bytes())?), *expected);
    }
    Ok(())
}

#[test]
fn testApplyVersionKeepsTheFragmentAfterTheVersion() -> TestResult {
    // getPathsWithFragment()
    assert_versions(&[
        ("sprite.svg#icon", None, "sprite.svg?v1#icon"),
        ("/sprite.svg#icon", None, "/sprite.svg?v1#icon"),
        ("sprite.svg#icon", Some("%2$s/%1$s"), "v1/sprite.svg#icon"),
        ("sprite.svg#", None, "sprite.svg?v1#"),
    ])
}

#[test]
fn testApplyVersionKeepsTheQueryString() -> TestResult {
    // getPathsWithQueryString()
    assert_versions(&[
        ("app.js?debug=1", None, "app.js?debug=1&v1"),
        (
            "/img.php?id=5&w=10",
            Some("%s?version=%s"),
            "/img.php?id=5&w=10&version=v1",
        ),
        ("app.js?debug=1", Some("%1$s?v=%2$s"), "app.js?debug=1&v=v1"),
        ("sprite.svg?x=1#icon", None, "sprite.svg?x=1&v1#icon"),
        ("sprite.svg#icon?x", None, "sprite.svg?v1#icon?x"),
        ("app.js?debug=1", Some("%s&v=%s"), "app.js?debug=1&v=v1"),
        ("app.js?debug=1", Some("%2$s/%1$s"), "v1/app.js?debug=1"),
        (
            "app.js?debug=1",
            Some("proxy?file=%s&v=%s"),
            "proxy?file=app.js?debug=1&v=v1",
        ),
    ])
}
