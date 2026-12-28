//! `FreshKeyTestTrait`: a store does not give its state to a key that has
//! no lock.
//!
//! Upstream: symfony/lock Tests/Store/FreshKeyTestTrait.php

use php2rs_rustfony_lock::Key;
use php2rs_rustfony_lock::persisting_store_interface::PersistingStoreInterface;

const METHOD: &str = "Symfony\\Component\\Lock\\Tests\\Store\\FreshKeyTestTrait::";

/// `testExistsOnFreshKeyDoesNotCreateState`.
pub fn exists_on_fresh_key_does_not_create_state(store: &dyn PersistingStoreInterface) {
    let key = Key::new(format!("{METHOD}testExistsOnFreshKeyDoesNotCreateState"));

    assert!(!store.exists(&key).unwrap());
    assert!(!key.has_state(&store.debug_type()));
}

/// `testDeleteOnFreshKeyDoesNotCreateState`.
pub fn delete_on_fresh_key_does_not_create_state(store: &dyn PersistingStoreInterface) {
    let key = Key::new(format!("{METHOD}testDeleteOnFreshKeyDoesNotCreateState"));

    store.delete(&key).unwrap();
    assert!(!key.has_state(&store.debug_type()));
}
