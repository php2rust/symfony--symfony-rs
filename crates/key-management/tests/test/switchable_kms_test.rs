//! `SwitchableKms`.
//!
//! Upstream: symfony/key-management Tests/Test/SwitchableKmsTest.php

use std::collections::BTreeMap;

use php2rs_compatibility_tools::value::PhpString;
use php2rs_rustfony_key_management::test::SwitchableKms;
use php2rs_rustfony_key_management::{
    DataKeyGeneratorInterface as _, DecrypterInterface as _, EncrypterInterface as _,
};

use crate::fixtures::in_memory;
use crate::support::{foreign, plaintext};

#[test]
fn testEveryCallGoesThroughWhileUp() {
    let kms = SwitchableKms::new(in_memory());
    let ciphertext = kms.encrypt(b"app", b"secret", b"aad").unwrap();
    assert_eq!(b"secret", &kms.decrypt(&ciphertext, b"aad").unwrap()[..]);

    let wrapped = kms.generate_data_key(b"app", 16, b"").unwrap().wrapped;
    let data_key = kms.unwrap_data_key(&wrapped, b"").unwrap();
    assert_eq!(16, plaintext(&data_key).unwrap().len());

    let wrapped = kms.wrap_data_key(b"other", b"a data key", b"").unwrap();
    let data_key = kms.unwrap_data_key(&wrapped, b"").unwrap();
    assert_eq!(b"a data key", &plaintext(&data_key).unwrap()[..]);

    let calls = [
        ("encrypt", 1),
        ("decrypt", 1),
        ("generateDataKey", 1),
        ("unwrapDataKey", 2),
        ("wrapDataKey", 1),
    ];
    assert_eq!(BTreeMap::from(calls), kms.calls());
    assert_eq!(
        ["app", "app", "other"].map(PhpString::from)[..],
        kms.key_ids()
    );
}

#[test]
fn testEveryCallThrowsWhileDown() {
    let failure = foreign("DomainException", "gone fishing");
    let kms = SwitchableKms::failing_with(in_memory(), failure);
    let ciphertext = kms.encrypt(b"app", b"secret", b"").unwrap();
    kms.set_down(true);

    for error in [
        kms.encrypt(b"app", b"secret", b"").unwrap_err(),
        kms.decrypt(&ciphertext, b"").unwrap_err(),
        kms.generate_data_key(b"app", 32, b"").unwrap_err(),
        kms.wrap_data_key(b"app", b"a data key", b"").unwrap_err(),
        kms.unwrap_data_key(&ciphertext, b"").unwrap_err(),
    ] {
        assert_eq!("DomainException", error.class);
        assert_eq!(b"gone fishing", error.message.as_bytes());
    }
    let calls = [
        ("encrypt", 2),
        ("decrypt", 1),
        ("generateDataKey", 1),
        ("wrapDataKey", 1),
        ("unwrapDataKey", 1),
    ];
    assert_eq!(BTreeMap::from(calls), kms.calls());
}

#[test]
fn testTheDefaultFailureIsAPlainRuntimeException() {
    let kms = SwitchableKms::new(in_memory());
    kms.set_down(true);
    let error = kms.encrypt(b"app", b"secret", b"").unwrap_err();
    assert_eq!("RuntimeException", error.class);
    assert_eq!(b"The backend is down.", error.message.as_bytes());
}

#[test]
fn testAClientComesBackUp() {
    let kms = SwitchableKms::new(in_memory());
    let ciphertext = kms.encrypt(b"app", b"secret", b"").unwrap();
    kms.set_down(true);
    kms.set_down(false);
    assert_eq!(b"secret", &kms.decrypt(&ciphertext, b"").unwrap()[..]);
}
