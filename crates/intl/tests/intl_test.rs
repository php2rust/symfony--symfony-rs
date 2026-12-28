//! Upstream: symfony/intl Tests/IntlTest.php
#![allow(clippy::expect_used)]

use std::path::Path;

use php2rs_rustfony_intl::Intl;

/// `assertStringMatchesFormat('%d.%d', $version)`.
fn is_version(version: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit());
    version
        .split_once('.')
        .is_some_and(|(major, minor)| digits(major) && digits(minor))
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
    assert!(is_version(
        &Intl::get_icu_data_version().expect("a version")
    ));
}

#[test]
fn testGetIcuStubVersionReadsTheVersionOfBundledStubs() {
    assert!(is_version(Intl::get_icu_stub_version()));
}

#[test]
fn testGetDataDirectoryReturnsThePathToIcuData() {
    assert!(Path::new(Intl::get_data_directory()).is_dir());
}
