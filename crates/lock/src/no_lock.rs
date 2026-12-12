//! `NoLock`: a lock that is always acquired.
//!
//! Upstream: symfony/lock NoLock.php

use crate::exception::Result;
use crate::lock_interface::{LockInterface, SharedLockInterface};

/// `NoLock`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoLock;

impl LockInterface for NoLock {
    fn acquire(&self, _blocking: bool) -> Result<bool> {
        Ok(true)
    }

    fn refresh(&self, _ttl: Option<f64>) -> Result<()> {
        Ok(())
    }

    fn is_acquired(&self) -> Result<bool> {
        Ok(true)
    }

    fn release(&self) -> Result<()> {
        Ok(())
    }

    fn is_expired(&self) -> bool {
        false
    }

    fn get_remaining_lifetime(&self) -> Option<f64> {
        None
    }
}

impl SharedLockInterface for NoLock {
    fn acquire_read(&self, _blocking: bool) -> Result<bool> {
        Ok(true)
    }
}
