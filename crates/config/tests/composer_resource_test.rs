//! ComposerResourceTest.php at symfony/config v8.2.3. Names and
//! assertions are PHPUnit's. PHP reflects its own Composer autoloader
//! (`ComposerAutoloaderInit*`, `Composer\Autoload\ClassLoader`); here the
//! program registers its autoloader's vendor directory, so the test makes
//! one (empty `vendor/composer/installed.json` and `ClassLoader.php`) in a
//! private temporary directory and registers it. `unserialize(serialize(...))`
//! is `from_serialized()` of `__serialize()`.
//!
//! Upstream: symfony/config Tests/Resource/ComposerResourceTest.php

use std::sync::{Mutex, PoisonError};

use common::TestResult;
use common::fs::{TempDir, mkdir, touch};
use php2rs_rustfony_config::composer::set_autoloader_vendors;
use php2rs_rustfony_config::resource::{
    ComposerResource, ResourceInterface, SelfCheckingResourceInterface,
};

use crate::common;

/// The autoloaders are process-wide: one test at a time registers them.
static AUTOLOADERS: Mutex<()> = Mutex::new(());

/// A Composer vendor directory, registered as the program's autoloader;
/// the path of its `Composer\Autoload\ClassLoader` file.
fn composer_vendor(dir: &TempDir) -> Vec<u8> {
    let vendor = dir.join("/vendor");
    let composer = dir.join("/vendor/composer");
    mkdir(&vendor);
    mkdir(&composer);
    touch(&dir.join("/vendor/composer/installed.json"), None);
    let class_loader = dir.join("/vendor/composer/ClassLoader.php");
    touch(&class_loader, None);
    set_autoloader_vendors([vendor]);
    class_loader
}

#[test]
fn testGetVendor() {
    let _lock = AUTOLOADERS.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = TempDir::new();
    let class_loader_file = composer_vendor(&dir);

    let res = ComposerResource::new();

    let mut found = false;

    for vendor in res.get_vendors() {
        if !vendor.is_empty() && class_loader_file.starts_with(&vendor) {
            found = true;
            break;
        }
    }

    assert!(found);
}

#[test]
fn testSerializeUnserialize() -> TestResult {
    let _lock = AUTOLOADERS.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = TempDir::new();
    composer_vendor(&dir);

    let res = ComposerResource::new();
    let ser = ComposerResource::from_serialized(&res.serialize()?)?;

    assert!(res.is_fresh(0)?);
    assert!(ser.is_fresh(0)?);

    assert_eq!(res, ser);
    Ok(())
}
