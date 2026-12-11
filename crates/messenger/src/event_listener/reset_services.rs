//! Port of `ResetServicesListener`: resets the services after each
//! handled message (every `interval` messages) and when the worker stops.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/ResetServicesListener.php

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use symfony_dependency_injection::services_resetter::ServicesResetterInterface;

use super::subscriber;
use crate::event::{WorkerRunningEvent, WorkerStoppedEvent};
use crate::exception::{Result, thrown};

/// `ResetServicesListener`.
pub struct ResetServicesListener {
    services_resetter: Arc<dyn ServicesResetterInterface>,
    interval: AtomicI64,
    count: AtomicI64,
}

impl fmt::Debug for ResetServicesListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResetServicesListener")
            .field("interval", &self.interval)
            .field("count", &self.count)
            .finish_non_exhaustive()
    }
}

impl ResetServicesListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\ResetServicesListener";

    /// `new ResetServicesListener($servicesResetter)`.
    pub fn new(services_resetter: Arc<dyn ServicesResetterInterface>) -> Self {
        Self {
            services_resetter,
            interval: AtomicI64::new(1),
            count: AtomicI64::new(0),
        }
    }

    /// `setInterval($interval)`.
    pub fn set_interval(&self, interval: i64) {
        self.interval.store(interval, Ordering::SeqCst);
    }

    /// `resetServices($event)`.
    ///
    /// # Errors
    ///
    /// What a reset method throws (PHP's `DivisionByZeroError` for an
    /// interval of 0).
    pub fn reset_services(&self, event: &WorkerRunningEvent) -> Result<()> {
        if event.is_worker_idle() {
            return Ok(());
        }
        let count = self.count.fetch_add(1, Ordering::SeqCst) + 1;
        let interval = self.interval.load(Ordering::SeqCst);
        if interval == 0 {
            return Err(thrown("DivisionByZeroError", "Modulo by zero"));
        }
        if 0 == count % interval {
            self.reset()?;
        }
        Ok(())
    }

    /// `resetServicesAtStop($event)`.
    ///
    /// # Errors
    ///
    /// What a reset method throws.
    pub fn reset_services_at_stop(&self, _event: &WorkerStoppedEvent) -> Result<()> {
        self.reset()
    }

    fn reset(&self) -> Result<()> {
        self.services_resetter
            .reset()
            .map_err(|e| thrown(&e.class(), e.message()))
    }
}

subscriber!(ResetServicesListener, ResetServicesListener::CLASS, [
    WorkerRunningEvent => "resetServices" => reset_services, -1024;
    WorkerStoppedEvent => "resetServicesAtStop" => reset_services_at_stop, -1024;
]);
