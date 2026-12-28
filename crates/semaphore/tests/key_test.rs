//! Upstream: symfony/semaphore Tests/KeyTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::serialize::{Classes, Constructor, serialize};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_semaphore::key::CLASS;
use php2rs_rustfony_semaphore::store::redis_store::CLASS as REDIS_STORE;
use php2rs_rustfony_semaphore::{Key, php};
use rstest::rstest;

use crate::support::method;

#[test]
fn testSerialize() {
    let key = Key::new(method("KeyTest", "testSerialize"), 5, 2).unwrap();
    key.set_state(
        REDIS_STORE,
        Value::from(php::base64_encode(&php::random_bytes(32))),
    );

    let copy = Key::unserialize(&key.serialize().unwrap(), &Classes::new())
        .unwrap()
        .and_then(|value| Key::from_value(&value))
        .unwrap();
    assert_eq!(5, copy.get_limit());
    assert_eq!(2, copy.get_weight());
    assert_eq!(key.get_state(REDIS_STORE), copy.get_state(REDIS_STORE));
    assert_eq!(key.get_remaining_lifetime(), copy.get_remaining_lifetime());
}

#[test]
fn testCannotSerializeUnserializableKey() {
    let key = Key::new(
        method("KeyTest", "testCannotSerializeUnserializableKey"),
        1,
        1,
    )
    .unwrap();
    key.mark_unserializable(None);

    let e = key.serialize().unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\UnserializableKeyException"),
        "{e:?}"
    );
}

/// `['resource' => 'r', 'limit' => ..., 'weight' => ..., 'expiringTime'
/// => null, 'state' => []]`.
fn data(limit: i64, weight: i64) -> PhpArray {
    let mut data = PhpArray::new();
    data.insert("resource", Value::from("r"));
    data.insert("limit", Value::Int(limit));
    data.insert("weight", Value::Int(weight));
    data.insert("expiringTime", Value::Null);
    data.insert("state", Value::Array(PhpArray::new()));
    data
}

#[rstest]
#[case::limit_below_1(data(0, 1))]
#[case::weight_below_1(data(2, 0))]
#[case::weight_above_limit(data(2, 3))]
fn testUnserializeRejectsInvariantViolations(#[case] data: PhpArray) {
    let e = Key::unserialize_data(&data).unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Semaphore\\Exception\\InvalidArgumentException"),
        "{e:?}"
    );
}

/// `KeyTestToStringGadget::$fired`.
static FIRED: AtomicBool = AtomicBool::new(false);

/// `KeyTestToStringGadget`: a `\Stringable` whose `__toString()` records
/// that it ran.
#[derive(Debug)]
struct KeyTestToStringGadget;

const GADGET: &str = "Symfony\\Component\\Semaphore\\Tests\\KeyTestToStringGadget";

impl PhpObject for KeyTestToStringGadget {
    fn class(&self) -> &'static str {
        GADGET
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn to_php_string(&self) -> Option<PhpString> {
        FIRED.store(true, Ordering::SeqCst);
        Some(PhpString::default())
    }

    fn is_stringable(&self) -> bool {
        true
    }
}

#[test]
fn testUnserializeRejectsStringableTrampoline() {
    let mut data = PhpArray::new();
    data.insert("resource", Value::new_object(KeyTestToStringGadget));
    data.insert("limit", Value::Int(1));
    data.insert("weight", Value::Int(1));
    data.insert("expiringTime", Value::Null);
    data.insert("state", Value::Array(PhpArray::new()));
    let mut payload = format!("O:{}:\"{CLASS}\":{}:{{", CLASS.len(), data.len()).into_bytes();
    for (key, value) in data.iter() {
        payload.extend_from_slice(serialize(&Value::from(key.clone())).as_bytes());
        payload.extend_from_slice(serialize(value).as_bytes());
    }
    payload.push(b'}');

    FIRED.store(false, Ordering::SeqCst);
    let mut classes = Classes::new();
    let constructor: Constructor = Arc::new(|_| Arc::new(KeyTestToStringGadget));
    classes.allow_with(GADGET, constructor);
    let thrown =
        Key::unserialize(&payload, &classes).expect_err("Expected BadMethodCallException.");
    assert_eq!("BadMethodCallException", thrown.class);

    assert!(
        !FIRED.load(Ordering::SeqCst),
        "__toString gadget must not fire during unserialize"
    );
}
