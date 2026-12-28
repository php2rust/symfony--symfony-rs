//! SodiumMarshallerTest.php at symfony/cache. Names and assertions are
//! PHPUnit's; `sodium_crypto_box_keypair()` and
//! `sodium_crypto_box_seal_open()` are `sodium_marshaller::keypair` and
//! `seal_open`. The PHPUnit mocks of the last two tests are
//! [`CountingMarshaller`]s. `opens_sealed_boxes_of_php` reads the sealed
//! boxes PHP 8.4.27's sodium wrote (`tests/data/sodium.json`,
//! `oracle/recorders/cache_sodium.php`).
//!
//! Upstream: symfony/cache Tests/Marshaller/SodiumMarshallerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpString, Value, php_array};
use php2rs_rustfony_cache::marshaller::{Marshalled, PhpException, to_array};
use php2rs_rustfony_cache::sodium_marshaller::{SodiumMarshaller, keypair, seal_open};
use php2rs_rustfony_cache::{DefaultMarshaller, MarshallerInterface};
use psr_cache::Throwable;

/// `setUp()`: `$this->decryptionKey`.
fn decryption_key() -> Vec<u8> {
    keypair()
}

fn values() -> Vec<(Vec<u8>, Value)> {
    vec![(b"a".to_vec(), Value::from("123"))]
}

fn assert_domain_exception(e: &Throwable, message: Option<&str>) {
    let e = PhpException::of(&**e).expect("a DomainException");
    assert_eq!("DomainException", e.class);
    if let Some(message) = message {
        assert_eq!(message, e.message);
    }
}

/// `$this->createMock(MarshallerInterface::class)`: counts the
/// `unmarshall()` calls and checks their argument.
#[derive(Debug, Default)]
struct CountingMarshaller {
    calls: AtomicUsize,
}

impl MarshallerInterface for CountingMarshaller {
    fn marshall(&self, _: &[(Vec<u8>, Value)]) -> Result<Marshalled, Throwable> {
        Ok((Vec::new(), Vec::new()))
    }

    fn unmarshall(&self, value: &[u8]) -> Result<Value, Throwable> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        // ->with('')->willReturn('')
        assert_eq!(b"", value);
        Ok(Value::from(""))
    }
}

#[test]
fn testMarshall() {
    let decryption_key = decryption_key();
    let default_marshaller = Arc::new(DefaultMarshaller::default());
    let sodium_marshaller = SodiumMarshaller::new(
        vec![decryption_key.clone()],
        Some(default_marshaller.clone()),
    )
    .unwrap();

    let (default_result, _) = default_marshaller.marshall(&values()).unwrap();

    let (mut sodium_result, _) = sodium_marshaller.marshall(&values()).unwrap();
    sodium_result[0].1 = PhpString::from(
        seal_open(sodium_result[0].1.as_bytes(), &decryption_key)
            .unwrap()
            .unwrap(),
    );

    assert_eq!(to_array(&default_result), to_array(&sodium_result));
}

#[test]
fn testUnmarshall() {
    let decryption_key = decryption_key();
    let default_marshaller: Arc<dyn MarshallerInterface> = Arc::new(DefaultMarshaller::default());
    let sodium_marshaller = SodiumMarshaller::new(
        vec![decryption_key.clone()],
        Some(default_marshaller.clone()),
    )
    .unwrap();

    let (sodium_result, _) = sodium_marshaller.marshall(&values()).unwrap();

    assert_eq!(
        Value::from("123"),
        sodium_marshaller
            .unmarshall(sodium_result[0].1.as_bytes())
            .unwrap()
    );

    let sodium_marshaller =
        SodiumMarshaller::new(vec![keypair(), decryption_key], Some(default_marshaller)).unwrap();

    assert_eq!(
        Value::from("123"),
        sodium_marshaller
            .unmarshall(sodium_result[0].1.as_bytes())
            .unwrap()
    );
}

#[test]
fn testUnmarshallThrowsOnUnencryptedValues() {
    let default_marshaller: Arc<dyn MarshallerInterface> = Arc::new(DefaultMarshaller::default());
    let sodium_marshaller =
        SodiumMarshaller::new(vec![decryption_key()], Some(default_marshaller.clone())).unwrap();

    let (default_result, _) = default_marshaller.marshall(&values()).unwrap();

    let e = sodium_marshaller
        .unmarshall(default_result[0].1.as_bytes())
        .unwrap_err();
    assert_domain_exception(&e, Some("Failed to decrypt value."));
}

#[test]
fn testUnmarshallThrowsWhenNoKeyMatches() {
    let default_marshaller: Arc<dyn MarshallerInterface> = Arc::new(DefaultMarshaller::default());

    let (other_result, _) =
        SodiumMarshaller::new(vec![keypair()], Some(default_marshaller.clone()))
            .unwrap()
            .marshall(&values())
            .unwrap();

    let sodium_marshaller =
        SodiumMarshaller::new(vec![decryption_key()], Some(default_marshaller)).unwrap();

    let e = sodium_marshaller
        .unmarshall(other_result[0].1.as_bytes())
        .unwrap_err();
    assert_domain_exception(&e, Some("Failed to decrypt value."));
}

#[test]
fn testUnmarshallDoesNotForwardUndecryptedValues() {
    let marshaller = Arc::new(CountingMarshaller::default());

    let sodium_marshaller =
        SodiumMarshaller::new(vec![decryption_key()], Some(marshaller.clone())).unwrap();

    // serialize(new \ArrayObject(['a' => '123']))
    let object =
        php2rs_compatibility_tools::value::object::ArrayObject::new(php_array!["a" => "123"]);
    let serialized = serialize(&Value::new_object(object));
    let e = sodium_marshaller
        .unmarshall(serialized.as_bytes())
        .unwrap_err();
    assert_domain_exception(&e, None);
    assert_eq!(0, marshaller.calls.load(Ordering::SeqCst));
}

#[test]
fn testUnmarshallForwardsEmptyValues() {
    let marshaller = Arc::new(CountingMarshaller::default());

    let sodium_marshaller =
        SodiumMarshaller::new(vec![decryption_key()], Some(marshaller.clone())).unwrap();

    assert_eq!(Value::from(""), sodium_marshaller.unmarshall(b"").unwrap());
    assert_eq!(1, marshaller.calls.load(Ordering::SeqCst));
}

fn hex(text: &serde_json::Value) -> Vec<u8> {
    let text = text.as_str().unwrap().as_bytes();
    text.chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

/// Not upstream's: the sealed boxes PHP wrote open with its key pair,
/// through the second key of a marshaller too, and not with another pair.
#[test]
fn opens_sealed_boxes_of_php() {
    let json: serde_json::Value = serde_json::from_str(include_str!("data/sodium.json")).unwrap();
    let pairs: Vec<Vec<u8>> = json["key_pairs"]
        .as_array()
        .unwrap()
        .iter()
        .map(hex)
        .collect();
    let marshaller = SodiumMarshaller::new(vec![keypair(), pairs[0].clone()], None).unwrap();
    for case in json["sealed"].as_array().unwrap() {
        let sealed = hex(&case["sealed"]);
        let serialized = hex(&case["serialized"]);
        assert_eq!(
            Some(serialized.clone()),
            seal_open(&sealed, &pairs[0]).unwrap()
        );
        assert_eq!(None, seal_open(&sealed, &pairs[1]).unwrap());
        assert_eq!(
            DefaultMarshaller::default()
                .unmarshall(&serialized)
                .unwrap(),
            marshaller.unmarshall(&sealed).unwrap()
        );
    }
}

/// Not upstream's: PHP's `SodiumException` for a key pair of the wrong
/// length, and the constructor's `InvalidArgumentException`.
#[test]
fn key_pair_errors() {
    let e = SodiumMarshaller::new(vec![b"abc".to_vec()], None)
        .unwrap()
        .marshall(&values())
        .unwrap_err();
    let e = PhpException::of(&*e).unwrap();
    assert_eq!("SodiumException", e.class);
    assert_eq!(
        "sodium_crypto_box_publickey(): Argument #1 ($key_pair) must be SODIUM_CRYPTO_BOX_KEYPAIRBYTES bytes long",
        e.message
    );

    let e = seal_open(b"xyz", b"abc").unwrap_err();
    let e = PhpException::of(&*e).unwrap();
    assert_eq!(
        "sodium_crypto_box_seal_open(): Argument #2 ($key_pair) must be SODIUM_CRYPTO_BOX_KEYPAIRBYTES bytes long",
        e.message
    );

    let e = SodiumMarshaller::new(Vec::new(), None).unwrap_err();
    assert_eq!(
        "At least one decryption key must be provided at index \"0\".",
        e.to_string()
    );
}
