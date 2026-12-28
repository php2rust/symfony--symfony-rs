//! Shared helpers for the Asset tests: stubs of the interfaces upstream's
//! tests mock.
//!
//! Upstream: none
#![allow(dead_code)]

use php2rs_rustfony_asset::Result;
use php2rs_rustfony_asset::context::ContextInterface;
use php2rs_rustfony_asset::version_strategy::VersionStrategyInterface;

/// The result of a test that may throw.
pub type TestResult = std::result::Result<(), Box<dyn std::error::Error + Send + Sync>>;

/// Bytes as text, for assertions.
pub fn s(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `createStub(ContextInterface::class)` with `getBasePath()` and
/// `isSecure()` answering these values (a stub's defaults: `''`, false).
#[derive(Debug, Clone, Default)]
pub struct StubContext {
    pub base_path: &'static str,
    pub secure: bool,
}

impl ContextInterface for StubContext {
    fn get_base_path(&self) -> Result<Vec<u8>> {
        Ok(self.base_path.as_bytes().to_vec())
    }

    fn is_secure(&self) -> Result<bool> {
        Ok(self.secure)
    }
}

/// `createStub(VersionStrategyInterface::class)` whose `applyVersion()`
/// answers one value (`getVersion()`: a stub's `''`).
#[derive(Debug, Clone)]
pub struct StubVersionStrategy(pub &'static str);

impl VersionStrategyInterface for StubVersionStrategy {
    fn get_version(&self, _path: &[u8]) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn apply_version(&self, _path: &[u8]) -> Result<Vec<u8>> {
        Ok(self.0.as_bytes().to_vec())
    }
}
