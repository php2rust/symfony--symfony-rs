//! Port of MapperAwareAssetPackageIntegrationTest.php, on the test kernel
//! of `kernel.rs`.
//!
//! Upstream: symfony/asset-mapper Tests/MapperAwareAssetPackageIntegrationTest.php

use crate::common::{TestResult, s};
use crate::kernel::{AssetMapperTestAppKernel, lock};

#[test]
fn testDefaultAssetPackageIsDecorated() -> TestResult {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let packages = &kernel.packages;
    assert_eq!(
        "/assets/file1-s0Rct6h.css",
        s(&packages.get_url(b"file1.css", None)?)
    );
    assert_eq!(
        "/non-existent.css",
        s(&packages.get_url(b"non-existent.css", None)?)
    );
    Ok(())
}
