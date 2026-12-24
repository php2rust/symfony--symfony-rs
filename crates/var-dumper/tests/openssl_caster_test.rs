//! Port of Symfony\Component\VarDumper\Tests\Caster\OpenSSLCasterTest.php
//! (feature `openssl`).
//!
//! Upstream: symfony/var-dumper Tests/Caster/OpenSSLCasterTest.php

#![cfg(feature = "openssl")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_var_dumper::ext::openssl::{KEYTYPE_RSA, OpenSslAsymmetricKey, OpenSslCsr};
use php2rs_rustfony_var_dumper::test::var_dumper_test_trait::VarDumperTestTrait;

fn assert_dump_matches_format(expected: &str, data: &Value) {
    VarDumperTestTrait::new().assert_dump_matches_format(&Value::from(expected), data, 0, "");
}

#[test]
fn testAsymmetricKey() {
    let mut options = PhpArray::new();
    options.insert("private_key_bits", Value::Int(1024));
    options.insert("private_key_type", Value::Int(KEYTYPE_RSA));
    let key = OpenSslAsymmetricKey::new(&options).unwrap();

    assert_dump_matches_format(
        r#"OpenSSLAsymmetricKey {
  bits: 1024
  key: """
    -----BEGIN PUBLIC KEY-----\n
    %A
    %A
    %A
    %A
    -----END PUBLIC KEY-----\n
    """
  type: 0
}"#,
        &Value::Object(Arc::new(key)),
    );
}

#[test]
fn testOpensslCsr() {
    let mut dn = PhpArray::new();
    for (name, value) in [
        ("countryName", "FR"),
        ("stateOrProvinceName", "Ile-de-France"),
        ("localityName", "Paris"),
        ("organizationName", "Symfony"),
        ("organizationalUnitName", "Security"),
        ("commonName", "symfony.com"),
        ("emailAddress", "test@symfony.com"),
    ] {
        dn.insert(name, Value::from(value));
    }
    let privkey = OpenSslAsymmetricKey::new(&PhpArray::new()).unwrap();
    let csr = OpenSslCsr::new(&dn, &privkey).unwrap();

    assert_dump_matches_format(
        r#"OpenSSLCertificateSigningRequest {
  countryName: "FR"
  stateOrProvinceName: "Ile-de-France"
  localityName: "Paris"
  organizationName: "Symfony"
  organizationalUnitName: "Security"
  commonName: "symfony.com"
  emailAddress: "test@symfony.com"
}"#,
        &Value::Object(Arc::new(csr)),
    );
}
