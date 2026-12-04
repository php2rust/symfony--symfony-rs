//! Upstream: symfony/intl Tests/IntlTest.php
#![allow(clippy::expect_used)]

use std::path::Path;

use symfony_intl::Intl;

/// `assertStringMatchesFormat('%d.%d', $version)`.
fn is_version(version: &str) -> bool {
    version
        .split_once('.')
        .is_some_and(|(a, b)| [a, b].iter().all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit())))
}

#[test]
fn testIsExtensionLoadedChecksIfIntlExtensionIsLoaded() {
    assert!(Intl::is_extension_loaded());
}

#[test]
fn testGetIcuVersionReadsTheVersionOfInstalledIcuLibrary() {
    assert!(is_version(Intl::get_icu_version().expect("a version")));
}

#[test]
fn testGetIcuDataVersionReadsTheVersionOfInstalledIcuData() {
    assert!(is_version(&Intl::get_icu_data_version().expect("a version")));
}

#[test]
fn testGetIcuStubVersionReadsTheVersionOfBundledStubs() {
    assert!(is_version(Intl::get_icu_stub_version()));
}

#[test]
fn testGetDataDirectoryReturnsThePathToIcuData() {
    assert!(Path::new(Intl::get_data_directory()).is_dir());
}
