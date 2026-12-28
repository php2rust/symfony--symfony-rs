//! Port of PackagesTest.php.
//!
//! `assertSame()` on a package is the same instance (`Arc::ptr_eq`).
//!
//! Upstream: symfony/asset Tests/PackagesTest.php

use std::sync::Arc;

use php2rs_rustfony_asset::version_strategy::{EmptyVersionStrategy, StaticVersionStrategy};
use php2rs_rustfony_asset::{Class, Package, PackageInterface, Packages};

use crate::common::{TestResult, s};

fn package(version: &str) -> Arc<dyn PackageInterface> {
    Arc::new(Package::new(
        Arc::new(StaticVersionStrategy::new(version, None)),
        None,
    ))
}

/// A `createStub(PackageInterface::class)`: a distinct instance.
fn stub() -> Arc<dyn PackageInterface> {
    Arc::new(Package::new(Arc::new(EmptyVersionStrategy), None))
}

#[test]
fn testGetterSetters() -> TestResult {
    let mut packages = Packages::default();
    let default = stub();
    packages.set_default_package(Arc::clone(&default));
    let a = stub();
    packages.add_package("a", Arc::clone(&a));

    assert!(Arc::ptr_eq(&default, &packages.get_package(None)?));
    assert!(Arc::ptr_eq(&a, &packages.get_package(Some(b"a"))?));

    let packages = Packages::new(
        Some(Arc::clone(&default)),
        [(b"a".to_vec(), Arc::clone(&a))],
    );

    assert!(Arc::ptr_eq(&default, &packages.get_package(None)?));
    assert!(Arc::ptr_eq(&a, &packages.get_package(Some(b"a"))?));
    Ok(())
}

#[test]
fn testGetVersion() -> TestResult {
    let packages = Packages::new(Some(package("default")), [(b"a".to_vec(), package("a"))]);

    assert_eq!(s(&packages.get_version(b"/foo", None)?), "default");
    assert_eq!(s(&packages.get_version(b"/foo", Some(b"a"))?), "a");
    Ok(())
}

#[test]
fn testGetUrl() -> TestResult {
    // upstream passes an ArrayIterator: any iterable
    let packages = Packages::new(
        Some(package("default")),
        std::iter::once((b"a".to_vec(), package("a"))),
    );

    assert_eq!(s(&packages.get_url(b"/foo", None)?), "/foo?default");
    assert_eq!(s(&packages.get_url(b"/foo", Some(b"a"))?), "/foo?a");
    Ok(())
}

#[test]
fn testNoDefaultPackage() {
    let error = Packages::default().get_package(None).err();
    assert!(error.is_some_and(|e| e.class().is_logic()));
}

#[test]
fn testUndefinedPackage() {
    let error = Packages::default().get_package(Some(b"a")).err();
    assert!(error.is_some_and(|e| e.class() == Class::InvalidArgument));
}
