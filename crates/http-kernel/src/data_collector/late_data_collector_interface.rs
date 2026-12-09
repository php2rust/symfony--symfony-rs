//! Port of Symfony\Component\HttpKernel\DataCollector\LateDataCollectorInterface.php.
//!
//! Upstream: symfony/http-kernel DataCollector/LateDataCollectorInterface.php

/// `LateDataCollectorInterface`: collects data once the response is sent.
pub trait LateDataCollectorInterface {
    /// `lateCollect()`.
    fn late_collect(&mut self);
}
