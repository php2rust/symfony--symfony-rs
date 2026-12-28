//! Port of Symfony\Component\HttpKernel\Controller\TraceableArgumentResolver.php:
//! times `getArguments()` as the `controller.get_arguments` stopwatch
//! event, stopped also when the resolver throws.
//!
//! Upstream: symfony/http-kernel Controller/TraceableArgumentResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_stopwatch::Stopwatch;

use crate::controller::{ArgumentResolverInterface, Controller, Parameter};
use crate::exception::Throwable;

/// `TraceableArgumentResolver`.
pub struct TraceableArgumentResolver {
    resolver: Arc<dyn ArgumentResolverInterface>,
    stopwatch: Arc<Stopwatch>,
}

impl std::fmt::Debug for TraceableArgumentResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TraceableArgumentResolver")
            .finish_non_exhaustive()
    }
}

impl TraceableArgumentResolver {
    /// `new TraceableArgumentResolver($resolver, $stopwatch)`.
    pub fn new(resolver: Arc<dyn ArgumentResolverInterface>, stopwatch: Arc<Stopwatch>) -> Self {
        Self {
            resolver,
            stopwatch,
        }
    }
}

impl ArgumentResolverInterface for TraceableArgumentResolver {
    fn get_arguments(
        &self,
        request: &RequestHandle,
        controller: &Controller,
        reflector: &[Parameter],
    ) -> Result<Vec<Value>, Throwable> {
        let e = self.stopwatch.start("controller.get_arguments", None);
        let arguments = self.resolver.get_arguments(request, controller, reflector);
        // The event was just started: stop() cannot fail.
        let _ = e.stop();
        arguments
    }
}
