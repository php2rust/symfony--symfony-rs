//! Port of `FlysystemKmsFactoryTest`.
//!
//! Upstream: symfony/flysystem-key-management Tests/FlysystemKmsFactoryTest.php

use std::sync::{Arc, Mutex};

use crypto_box::SecretKey;
use crypto_box::aead::OsRng;
use php2rs_compatibility_tools::value::Thrown;
use php2rs_rustfony_flysystem_key_management::{
    FilesystemReader, FlysystemKmsFactory, FlysystemLocator, ReadError,
};
use rstest::rstest;
use symfony_key_management::exception::{INVALID_ARGUMENT, UNSUPPORTED_SCHEME};
use symfony_key_management::factory::KmsFactoryInterface as _;
use symfony_key_management::local::{OpenSslKms, SealedBoxKms, SodiumKms};
use symfony_key_management::{Dsn, KmsInterface};
use symfony_service_contracts::ResetInterface as _;

use crate::support::{assert_throws, reader};

fn dsn(dsn: &str) -> Dsn {
    Dsn::from_string(dsn.as_bytes()).unwrap()
}

/// `new FlysystemKmsFactory(new ServiceLocator([]))`.
fn empty_factory() -> FlysystemKmsFactory {
    FlysystemKmsFactory::new(Arc::new(FlysystemLocator::default()))
}

/// The factory whose container has the storage `fs`.
fn factory(storage: Arc<dyn FilesystemReader>) -> FlysystemKmsFactory {
    FlysystemKmsFactory::new(Arc::new(FlysystemLocator::new([("fs", storage)])))
}

#[rstest]
#[case::sodium("sodium+fly://service/path")]
#[case::openssl("openssl+fly://service/path")]
#[case::sealed_box("sodium-sealed-box+fly://service/path")]
fn testSupportsAllFlysystemVariants(#[case] variant: &str) {
    assert!(empty_factory().supports(&dsn(variant)));
}

#[test]
fn testRejectsNonFlysystemSchemes() {
    for other in [
        "sodium://?keys[a]=AAAA",
        "openssl+dir:///tmp",
        "hashicorp-vault-transit://x@host",
    ] {
        assert!(!empty_factory().supports(&dsn(other)), "{other}");
    }
}

#[test]
fn testCreateOnUnsupportedSchemeThrows() {
    let result = empty_factory().create(&dsn("hashicorp-vault-transit://x@host"));
    assert_throws(UNSUPPORTED_SCHEME, "", result);
}

/// A round trip with this key in the file `app`.
#[track_caller]
fn assert_round_trip(class: &str, dsn_text: &str, key: Vec<u8>) {
    let factory = factory(reader(move |path| {
        if path == b"app" {
            return Ok(key.clone());
        }
        let message = format!("Unexpected path: {}", path.escape_ascii());
        Err(ReadError::Other(Thrown::new("LogicException", message, 0)))
    }));
    let kms = factory.create(&dsn(dsn_text)).unwrap();

    assert_eq!(kms.class(), class);
    let ciphertext = kms.encrypt(b"app", b"hello", b"").unwrap();
    assert_eq!(kms.decrypt(&ciphertext, b"").unwrap(), b"hello");
}

#[test]
fn testSodiumFlysystemRoundTrip() {
    let key = symfony_key_management::crypto::random_bytes(32).unwrap();
    assert_round_trip(SodiumKms::CLASS, "sodium+fly://fs", key);
}

#[test]
fn testOpenSslFlysystemRoundTrip() {
    let key = symfony_key_management::crypto::random_bytes(32).unwrap();
    assert_round_trip(OpenSslKms::CLASS, "openssl+fly://fs", key);
}

/// `sodium_crypto_box_keypair()`: the secret key, then the public key.
fn keypair() -> Vec<u8> {
    let secret = SecretKey::generate(&mut OsRng);
    [secret.to_bytes(), *secret.public_key().as_bytes()].concat()
}

#[test]
fn testSealedBoxFlysystemRoundTrip() {
    let keypair = keypair();
    assert_round_trip(SealedBoxKms::CLASS, "sodium-sealed-box+fly://fs", keypair);
}

#[track_caller]
fn assert_refused(text: &str, message: &str) {
    assert_throws(
        INVALID_ARGUMENT,
        message,
        empty_factory().create(&dsn(text)),
    );
}

#[test]
fn testRequiresHost() {
    assert_refused("sodium+fly:///path", "service id as host");
}

#[test]
fn testRejectsUnknownService() {
    assert_refused("sodium+fly://missing/path", "not registered");
}

#[test]
fn testUnknownDsnOptionIsRejected() {
    assert_refused(
        "sodium+fly://fs/keys?extension=.bin",
        "Unknown option \"extension\"",
    );
}

#[test]
fn testArrayDsnOptionIsRejected() {
    assert_refused("sodium+fly://fs/keys?ext[]=.bin", "\"ext\" option");
}

#[test]
fn testInvalidResetOptionIsRejected() {
    let text = "sodium+fly://fs/keys?reset=sometimes";
    assert_refused(text, "\"reset\" option");
    assert_refused(text, "must be a boolean");
}

/// The factory whose storage keeps the paths that it reads.
fn recording_factory() -> (FlysystemKmsFactory, Arc<Mutex<Vec<String>>>) {
    let reads = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&reads);
    let factory = factory(reader(move |path| {
        log.lock().unwrap().push(path.escape_ascii().to_string());
        Ok(vec![0xaa; 32])
    }));
    (factory, reads)
}

fn encrypt(kms: &dyn KmsInterface) {
    kms.encrypt(b"app", b"hello", b"").unwrap();
}

#[test]
fn testHonoursPathAndExtensionOptions() {
    let (factory, reads) = recording_factory();
    let kms = factory.create(&dsn("openssl+fly://fs/keys?ext=.bin"));
    encrypt(&*kms.unwrap());

    assert_eq!(*reads.lock().unwrap(), ["keys/app.bin"]);
}

#[test]
fn testOnlyOptedInLoadersAreClearedOnReset() {
    let (factory, reads) = recording_factory();
    let create = |text| factory.create(&dsn(text)).unwrap();
    let resettable = create("openssl+fly://fs/resettable?reset=1");
    let retained = create("openssl+fly://fs/retained");

    for _ in 0..2 {
        encrypt(&*resettable);
        encrypt(&*retained);
    }
    assert_eq!(*reads.lock().unwrap(), ["resettable/app", "retained/app"]);

    factory.reset();

    encrypt(&*resettable);
    encrypt(&*retained);
    assert_eq!(
        *reads.lock().unwrap(),
        ["resettable/app", "retained/app", "resettable/app"]
    );
}
