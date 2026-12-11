//! `ExpiringStoreTrait::checkNotExpired()`.
//!
//! Upstream: symfony/lock Store/ExpiringStoreTrait.php

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::persisting_store_interface::PersistingStoreInterface;

/// `checkNotExpired($key)`: for an expired key, deletes it from `store`
/// (errors swallowed) and throws `LockExpiredException`.
pub fn check_not_expired(
    store: &(impl PersistingStoreInterface + ?Sized),
    key: &Key,
) -> Result<()> {
    if key.is_expired() {
        // Errors are swallowed so as not to hide the original issue.
        let _ = store.delete(key);
        return Err(Exception::new(
            ExceptionClass::LockExpired,
            format!("Failed to store the \"{key}\" lock."),
        ));
    }
    Ok(())
}
