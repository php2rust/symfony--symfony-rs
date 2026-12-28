//! Port of VersionStrategy/EmptyVersionStrategyTest.php.
//!
//! Upstream: symfony/asset Tests/VersionStrategy/EmptyVersionStrategyTest.php

use php2rs_rustfony_asset::version_strategy::{EmptyVersionStrategy, VersionStrategyInterface};

use crate::common::TestResult;

#[test]
fn testGetVersion() -> TestResult {
    let empty_version_strategy = EmptyVersionStrategy;
    let path = b"test-path";

    assert_eq!(empty_version_strategy.get_version(path)?, b"");
    Ok(())
}

#[test]
fn testApplyVersion() -> TestResult {
    let empty_version_strategy = EmptyVersionStrategy;
    let path = b"test-path";

    assert_eq!(empty_version_strategy.apply_version(path)?, path);
    Ok(())
}
