//! Port of Symfony\Component\HttpKernel\Controller\TraceableControllerResolver.php:
//! times `getController()` as the `controller.get_callable` stopwatch
//! event, stopped also when the resolver throws.
//!
//! Upstream: symfony/http-kernel Controller/TraceableControllerResolver.php

use std::sync::Arc;

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_stopwatch::Stopwatch;

use crate::controller::{Controller, ControllerResolverInterface};
use crate::exception::Throwable;

/// `TraceableControllerResolver`.
pub struct TraceableControllerResolver {
    resolver: Arc<dyn ControllerResolverInterface>,
    stopwatch: Arc<Stopwatch>,
}

impl std::fmt::Debug for TraceableControllerResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TraceableControllerResolver")
            .finish_non_exhaustive()
    }
}

impl TraceableControllerResolver {
    /// `new TraceableControllerResolver($resolver, $stopwatch)`.
    pub fn new(resolver: Arc<dyn ControllerResolverInterface>, stopwatch: Arc<Stopwatch>) -> Self {
        Self {
            resolver,
            stopwatch,
        }
    }
}

impl TraceableControllerResolver {
    /// `getController()`'s timing: `get_controller` run as the
    /// `controller.get_callable` stopwatch event, stopped also when it
    /// throws.
    ///
    /// # Errors
    ///
    /// What `get_controller` throws.
    pub fn time(
        stopwatch: &Stopwatch,
        get_controller: impl FnOnce() -> Result<Option<Controller>, Throwable>,
    ) -> Result<Option<Controller>, Throwable> {
        let e = stopwatch.start("controller.get_callable", None);
        let controller = get_controller();
        // The event was just started: stop() cannot fail.
        let _ = e.stop();
        controller
    }
}

impl ControllerResolverInterface for TraceableControllerResolver {
    fn get_controller(&self, request: &RequestHandle) -> Result<Option<Controller>, Throwable> {
        Self::time(&self.stopwatch, || self.resolver.get_controller(request))
    }
}
