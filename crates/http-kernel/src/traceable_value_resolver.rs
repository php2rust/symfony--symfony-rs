//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\TraceableValueResolver.php:
//! times a value resolver's `resolve()` as a stopwatch event named after
//! the resolver, in the `controller.argument_value_resolver` category.
//!
//! PHP's `resolve()` is a generator, whose event stops once its caller
//! has read all the values; here the values are a list, so the event stops
//! when the inner resolver returns (also when it throws).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/TraceableValueResolver.php

use std::sync::Arc;

use php_value::Value;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_stopwatch::Stopwatch;

use crate::argument_resolver::ValueResolverInterface;
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::Throwable;

/// `TraceableValueResolver` (`final`).
pub struct TraceableValueResolver {
    inner: Arc<dyn ValueResolverInterface>,
    stopwatch: Arc<Stopwatch>,
}

impl std::fmt::Debug for TraceableValueResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TraceableValueResolver")
            .field("inner", &self.inner.class())
            .finish_non_exhaustive()
    }
}

impl TraceableValueResolver {
    /// `TraceableValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\TraceableValueResolver";

    /// `new TraceableValueResolver($inner, $stopwatch)`.
    pub fn new(inner: Arc<dyn ValueResolverInterface>, stopwatch: Arc<Stopwatch>) -> Self {
        Self { inner, stopwatch }
    }

    /// The resolver it times.
    pub fn inner(&self) -> &Arc<dyn ValueResolverInterface> {
        &self.inner
    }
}

impl ValueResolverInterface for TraceableValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let method = format!("{}::resolve", self.inner.class());
        self.stopwatch
            .start(&method, Some("controller.argument_value_resolver"));

        let resolved = self.inner.resolve(request, argument);
        // The event was just started: stop() cannot fail.
        let _ = self.stopwatch.stop(&method);
        resolved
    }

    fn key_name(&self) -> Option<String> {
        self.inner.key_name()
    }
}
