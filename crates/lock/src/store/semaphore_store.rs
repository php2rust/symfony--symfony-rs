//! `SemaphoreStore`: locks on System V semaphores (ext-sysvsem).
//!
//! System V semaphores need the C library's `semget()` family, which this
//! workspace cannot call without `unsafe`, so this port behaves as PHP
//! without ext-sysvsem: [`SemaphoreStore::is_supported`] is false and the
//! constructor throws upstream's `InvalidArgumentException`.
//!
//! Upstream: symfony/lock Store/SemaphoreStore.php

use crate::exception::{Exception, Result};

/// `SemaphoreStore::class`.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\SemaphoreStore";

/// `SemaphoreStore`.
#[derive(Clone, Debug)]
pub struct SemaphoreStore {
    project_id: String,
}

impl SemaphoreStore {
    /// `SemaphoreStore::isSupported()`: `extension_loaded('sysvsem')`.
    pub fn is_supported() -> bool {
        false
    }

    /// `new SemaphoreStore($projectId)`.
    pub fn new(project_id: &str) -> Result<Self> {
        if !Self::is_supported() {
            return Err(Exception::invalid_argument(
                "Semaphore extension (sysvsem) is required.",
            ));
        }
        Ok(Self {
            project_id: project_id.to_owned(),
        })
    }

    /// The project id that separates this store's semaphores.
    pub fn project_id(&self) -> &str {
        &self.project_id
    }
}
