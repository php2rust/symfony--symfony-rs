//! Upstream: symfony/lock Tests/KeyTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::serialize::{Classes, Constructor, serialize};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::key::CLASS;

use crate::support::{method, time_sensitive};

#[test]
fn testSerialize() {
    let _clock = time_sensitive();
    let key = Key::new(method("KeyTest", "testSerialize"));
    key.reduce_lifetime(1.0);
    key.set_state("foo", Value::from("bar"));

    let copy = Key::unserialize(&key.serialize().unwrap(), &Classes::new())
        .unwrap()
        .and_then(|value| Key::from_value(&value))
        .unwrap();
    assert_eq!(key.get_state("foo"), copy.get_state("foo"));
    let delta = key.get_remaining_lifetime().unwrap() - copy.get_remaining_lifetime().unwrap();
    assert!(delta.abs() <= 0.001, "{delta}");
}

#[test]
fn testLegacyPayloadCanBeUnserialized() {
    let serialized = php2rs_compatibility_tools::value::base64::decode_strict(b"TzoyNjoiU3ltZm9ueVxDb21wb25lbnRcTG9ja1xLZXkiOjM6e3M6MzY6IgBTeW1mb255XENvbXBvbmVudFxMb2NrXEtleQByZXNvdXJjZSI7czo2OiJsZWdhY3kiO3M6NDA6IgBTeW1mb255XENvbXBvbmVudFxMb2NrXEtleQBleHBpcmluZ1RpbWUiO047czozMzoiAFN5bWZvbnlcQ29tcG9uZW50XExvY2tcS2V5AHN0YXRlIjthOjA6e319").unwrap();

    let value = Key::unserialize(&serialized, &Classes::new())
        .unwrap()
        .unwrap();

    let key = Key::from_value(&value).expect("an instance of Key");
    assert_eq!("legacy", key.to_string());
    assert_eq!(None, key.get_remaining_lifetime());
}

#[test]
fn testUnserialize() {
    let key = Key::new(method("KeyTest", "testUnserialize"));
    key.mark_unserializable();

    let e = key.serialize().unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\UnserializableKeyException"),
        "{e:?}"
    );
}

/// `KeyTestToStringGadget::$fired`.
static FIRED: AtomicBool = AtomicBool::new(false);

/// `KeyTestToStringGadget`: a `\Stringable` whose `__toString()` records
/// that it ran.
#[derive(Debug)]
struct KeyTestToStringGadget;

const GADGET: &str = "Symfony\\Component\\Lock\\Tests\\KeyTestToStringGadget";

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
