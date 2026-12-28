//! `OpenSslKmsFactory`.
//!
//! Upstream: symfony/key-management Tests/Local/OpenSslKmsFactoryTest.php

use php2rs_rustfony_key_management::exception::{INVALID_ARGUMENT, UNSUPPORTED_SCHEME};
use php2rs_rustfony_key_management::factory::KmsFactoryInterface as _;
use php2rs_rustfony_key_management::local::{OpenSslKms, OpenSslKmsFactory};
use php2rs_rustfony_key_management::{Dsn, base64_url_safe};
use rstest::rstest;

use crate::support::{TempDir, assert_throws, assert_throws_message, random};

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

fn inline(key: &str) -> Dsn {
    dsn(&format!("openssl://?keys[app]={key}"))
}

fn assert_round_trip(dsn: &Dsn) {
    let kms = OpenSslKmsFactory.create(dsn).unwrap();
    assert_eq!(OpenSslKms::CLASS, kms.class());
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(b"hello", &kms.decrypt(&ciphertext, b"").unwrap()[..]);
}

#[rstest]
#[case::memory("openssl://?keys[a]=AAAA")]
#[case::filesystem("openssl+dir:///tmp")]
fn testSupportsBuiltInSchemes(#[case] value: &str) {
    assert!(OpenSslKmsFactory.supports(&dsn(value)));
}

#[test]
fn testRejectsForeignSchemes() {
    assert!(!OpenSslKmsFactory.supports(&dsn("sodium://?keys[a]=AAAA")));
}

#[test]
fn testFlysystemSchemeIsNotHandledByThisFactory() {
    assert!(!OpenSslKmsFactory.supports(&dsn("openssl+fly://service/path")));
}

#[test]
fn testCreateOnUnsupportedSchemeThrows() {
    assert_throws(
        UNSUPPORTED_SCHEME,
        OpenSslKmsFactory.create(&dsn("hashicorp-vault-transit://x@host")),
    );
}

#[test]
fn testInMemoryDsnRejectsAKeyWhosePlusBecameASpace() {
    let key = php2rs_compatibility_tools::value::base64::encode(&b"\xfb\xef\xbe".repeat(11));
    assert_throws_message(
        INVALID_ARGUMENT,
        "Key \"app\" in the DSN contains whitespace: inline keys must be base64url-encoded or percent-encoded (\"+\" as \"%2B\").",
        OpenSslKmsFactory.create(&inline(&key)),
    );
}

#[test]
fn testInMemoryDsnRequiresAtLeastOneKey() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "at least one key",
        OpenSslKmsFactory.create(&dsn("openssl://")),
    );
}

#[test]
fn testFilesystemDsnRequiresPath() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "directory path",
        OpenSslKmsFactory.create(&dsn("openssl+dir://")),
    );
}

#[test]
fn testInMemoryDsnRoundTrips() {
    assert_round_trip(&inline(&base64_url_safe::encode(&random(32))));
}

#[test]
fn testInMemoryDsnAcceptsBase64UrlWithoutPadding() {
    assert_round_trip(&inline(&base64_url_safe::encode(&[0xfe; 32])));
}

#[test]
fn testInMemoryDsnAcceptsAPercentEncodedStandardBase64Key() {
    let key = [&b"\xfb\xef\xbe".repeat(10)[..], b"xx"].concat();
    let key = php2rs_compatibility_tools::value::base64::encode(&key)
        .replace('+', "%2B")
        .replace('/', "%2F")
        .replace('=', "%3D");
    assert_round_trip(&inline(&key));
}

#[test]
fn testInMemoryDsnRejectsNonBase64() {
    assert_throws_message(
        INVALID_ARGUMENT,
        "base64-",
        OpenSslKmsFactory.create(&inline("not-base64$$$")),
    );
}

fn directory(dir: &TempDir) -> Dsn {
    let mut dsn = Dsn::new("openssl+dir");
    dsn.path = dir.bytes().into();
    dsn
}

#[test]
fn testFilesystemDsnReadsKeys() {
    let dir = TempDir::new("factory");
    dir.write("app", &random(32));
    assert_round_trip(&directory(&dir));
}

#[test]
fn testFilesystemDsnHonoursExtensionOption() {
    let dir = TempDir::new("factory");
    dir.write("app.bin", &random(32));
    let mut dsn = directory(&dir);
    dsn.options = php2rs_compatibility_tools::value::php_array!["ext" => ".bin"];
    assert_round_trip(&dsn);
}
