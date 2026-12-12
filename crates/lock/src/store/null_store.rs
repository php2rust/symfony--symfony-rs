//! `NullStore`: a store that locks nothing.
//!
//! Upstream: symfony/lock Store/NullStore.php

use crate::exception::Result;
use crate::key::Key;
use crate::persisting_store_interface::{
    BlockingSharedLockStoreInterface, PersistingStoreInterface, SharedLockStoreInterface,
};

/// `NullStore::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\NullStore";

/// `NullStore`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullStore;

impl NullStore {
    /// `new NullStore()`.
    pub fn new() -> Self {
        Self
    }
}

impl PersistingStoreInterface for NullStore {
    fn save(&self, _key: &Key) -> Result<()> {
        Ok(())
    }

    fn delete(&self, _key: &Key) -> Result<()> {
        Ok(())
    }

    fn exists(&self, _key: &Key) -> Result<bool> {
        Ok(false)
    }

    fn put_off_expiration(&self, _key: &Key, _ttl: f64) -> Result<()> {
        Ok(())
    }

    fn as_shared(&self) -> Option<&dyn SharedLockStoreInterface> {
        Some(self)
    }

    fn as_blocking_shared(&self) -> Option<&dyn BlockingSharedLockStoreInterface> {
        Some(self)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}

impl SharedLockStoreInterface for NullStore {
    fn save_read(&self, _key: &Key) -> Result<()> {
        Ok(())
    }
}

impl BlockingSharedLockStoreInterface for NullStore {
    fn wait_and_save_read(&self, _key: &Key) -> Result<()> {
        Ok(())
    }
}
