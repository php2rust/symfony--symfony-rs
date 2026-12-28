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
