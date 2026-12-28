//! SelfCheckingResourceCheckerTest.php at symfony/config v8.2.2. Names and
//! assertions are PHPUnit's. `serialize()` and `unserialize()` are
//! `serialize()` and `from_serialized()`.
//!
//! Upstream: symfony/config Tests/Resource/SelfCheckingResourceCheckerTest.php

use common::TestResult;
use common::cache::checker_cache_lock;
use common::fs::{TempDir, time, touch, unlink};
use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_config::resource::{
    GlobResource, ResourceInterface, SelfCheckingResourceChecker,
};
use php2rs_rustfony_config::{Error, ResourceCheckerInterface};

use crate::common;

fn set_up() -> TempDir {
    let dir = TempDir::new();
    touch(&dir.join("/a.txt"), None);
    dir
}

fn serialized(dir: &TempDir) -> Result<PhpArray, Error> {
    GlobResource::new(&dir.path(), b"/*.txt", false, false, PhpArray::new())?.serialize()
}

fn is_fresh(resource: &PhpArray, timestamp: i64) -> Result<bool, Error> {
    SelfCheckingResourceChecker::new()
        .is_fresh(&GlobResource::from_serialized(resource)?, timestamp)
}

#[test]
fn testGlobResourceIsCheckedOnceForCachesWrittenAtDifferentTimes() -> TestResult {
    let _lock = checker_cache_lock();
    let dir = set_up();
    let resource = serialized(&dir)?;

    assert!(is_fresh(&resource, 1)?);

    touch(&dir.join("/b.txt"), None);

    // the same glob dumped in another cache is not scanned again
    assert!(is_fresh(&resource, 2)?);
    Ok(())
}

#[test]
fn testGlobResourcesDumpedWithDifferentHashesAreCheckedSeparately() -> TestResult {
    let _lock = checker_cache_lock();
    let dir = set_up();
    let stale_resource = serialized(&dir)?;

    touch(&dir.join("/b.txt"), None);
    let fresh_resource = serialized(&dir)?;

    assert!(is_fresh(&fresh_resource, 1)?);
    assert!(!is_fresh(&stale_resource, 2)?);
    Ok(())
}

#[test]
fn testStaleGlobResourceIsCheckedAgainOnceItsCacheIsWrittenAgain() -> TestResult {
    let _lock = checker_cache_lock();
    let dir = set_up();
    let resource = serialized(&dir)?;

    touch(&dir.join("/b.txt"), None);
    assert!(!is_fresh(&resource, 1)?);

    unlink(&dir.join("/b.txt"));
    assert!(is_fresh(&resource, 2)?);
    Ok(())
}

#[test]
fn testGlobResourceIsCheckedAgainForACacheWrittenAfterItsLastCheck() -> TestResult {
    let _lock = checker_cache_lock();
    let dir = set_up();
    let resource = serialized(&dir)?;

    assert!(is_fresh(&resource, 1)?);

    touch(&dir.join("/b.txt"), None);

    assert!(!is_fresh(&resource, time() + 10)?);
    Ok(())
}
