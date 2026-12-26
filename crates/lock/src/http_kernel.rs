//! The locks of `HttpKernel`'s `#[Lock]` (feature `http-kernel`).
//!
//! Upstream: none

use std::sync::Arc;

use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::request_lock::{RequestLock, RequestLockFactory};

use crate::exception::Result;
use crate::lock::Lock;
use crate::lock_factory::LockFactory;
use crate::lock_interface::{LockInterface, SharedLockInterface};
use crate::no_lock::NoLock;
use crate::rate_limiter::error;

fn thrown<T>(result: Result<T>) -> std::result::Result<T, Throwable> {
    result.map_err(|e| Arc::new(error(&e)) as Throwable)
}

macro_rules! request_lock {
    ($lock:ty, $class:literal) => {
        impl RequestLock for $lock {
            fn class(&self) -> &'static str {
                $class
            }

            fn acquire(&self, blocking: bool) -> std::result::Result<bool, Throwable> {
                thrown(LockInterface::acquire(self, blocking))
            }

            fn acquire_read(&self, blocking: bool) -> std::result::Result<bool, Throwable> {
                thrown(SharedLockInterface::acquire_read(self, blocking))
            }

            fn refresh(&self, ttl: Option<f64>) -> std::result::Result<(), Throwable> {
                thrown(LockInterface::refresh(self, ttl))
            }

            fn is_acquired(&self) -> std::result::Result<bool, Throwable> {
                thrown(LockInterface::is_acquired(self))
            }

            fn release(&self) -> std::result::Result<(), Throwable> {
                thrown(LockInterface::release(self))
            }

            fn is_expired(&self) -> bool {
                LockInterface::is_expired(self)
            }

            fn get_remaining_lifetime(&self) -> Option<f64> {
                LockInterface::get_remaining_lifetime(self)
            }
        }
    };
}

request_lock!(Lock, "Symfony\\Component\\Lock\\Lock");
request_lock!(NoLock, "Symfony\\Component\\Lock\\NoLock");

impl RequestLockFactory for LockFactory {
    fn create_lock(&self, resource: &str, ttl: Option<f64>) -> Arc<dyn RequestLock> {
        Arc::new(Self::create_lock(self, resource, ttl, true))
    }
}
