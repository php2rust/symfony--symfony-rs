//! `Dsn`.
//!
//! Upstream: symfony/key-management Tests/DsnTest.php

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_key_management::Dsn;
use php2rs_rustfony_key_management::exception::INVALID_ARGUMENT;

use crate::support::{assert_throws, assert_throws_message};

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

#[test]
fn testFullDsn() {
    let dsn = dsn(
        "hashicorp-vault-transit://AKIA:s%2Fcret@vault.example.com:8200/v1/?mount=transit&namespace=tenant-a",
    );
    assert_eq!("hashicorp-vault-transit", dsn.scheme);
    assert_eq!(Some("vault.example.com".into()), dsn.host);
    assert_eq!(Some("AKIA".into()), dsn.user);
    assert_eq!(Some("s/cret".into()), dsn.password);
    assert_eq!(Some(8200), dsn.port);
    assert_eq!(b"/v1/", dsn.path.as_bytes());
    assert_eq!(Some(&Value::string("transit")), dsn.get_option("mount"));
    assert_eq!(
        Some(&Value::string("tenant-a")),
        dsn.get_option("namespace")
    );
}

#[test]
fn testHostlessDsn() {
    let dsn = dsn("sodium://?keys[app]=AAAA");
    assert_eq!("sodium", dsn.scheme);
    assert_eq!(None, dsn.host);
    assert_eq!(
        Some(&Value::from(php_array!["app" => "AAAA"])),
        dsn.get_option("keys")
    );
}

#[test]
fn testPathOnlyDsn() {
    let dsn = dsn("sodium+dir:///etc/keys?ext=.bin");
    assert_eq!("sodium+dir", dsn.scheme);
    assert_eq!(None, dsn.host);
    assert_eq!(b"/etc/keys", dsn.path.as_bytes());
    assert_eq!(Some(&Value::string(".bin")), dsn.get_option("ext"));
}

/// A default is `unwrap_or()` here.
#[test]
fn testGetOptionDefaults() {
    let dsn = dsn("sodium://?a=1");
    assert_eq!(Some(&Value::string("1")), dsn.get_option("a"));
    assert_eq!(None, dsn.get_option("missing"));
}

#[test]
fn testGetRequiredOptionThrowsWhenMissing() {
    let dsn = dsn("sodium://?a=1");
    assert_throws_message(
        INVALID_ARGUMENT,
        "Required DSN option \"b\"",
        dsn.get_required_option("b").cloned(),
    );
}

#[test]
fn testMissingScheme() {
    assert_throws(INVALID_ARGUMENT, Dsn::from_string(b"not-a-dsn"));
}

#[test]
fn testInvalidDsn() {
    assert_throws(INVALID_ARGUMENT, Dsn::from_string(b"http://:invalid"));
}
