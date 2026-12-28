//! `UnserializableTestTrait::testUnserializableKey`.
//!
//! Upstream: symfony/lock Tests/Store/UnserializableTestTrait.php

use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface;

/// `testUnserializableKey`.
pub fn unserializable_key(store: &dyn PersistingStoreInterface) {
    let key = Key::new(
        "Symfony\\Component\\Lock\\Tests\\Store\\UnserializableTestTrait::testUnserializableKey",
    );

    store.save(&key).unwrap();
    assert!(store.exists(&key).unwrap());

    let e = key.serialize().unwrap_err();
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\UnserializableKeyException"),
        "{e:?}"
    );
}
