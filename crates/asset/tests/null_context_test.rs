//! Port of Context/NullContextTest.php.
//!
//! Upstream: symfony/asset Tests/Context/NullContextTest.php

use php2rs_rustfony_asset::context::{ContextInterface, NullContext};

use crate::common::TestResult;

#[test]
fn testGetBasePath() -> TestResult {
    let null_context = NullContext;

    assert_eq!(null_context.get_base_path()?, b"");
    Ok(())
}

#[test]
fn testIsSecure() -> TestResult {
    let null_context = NullContext;

    assert!(!null_context.is_secure()?);
    Ok(())
}
