//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\TraceableValueResolver.php
//! and TraceableSourceValueResolver.php:
//! times a value resolver's `resolve()` as a stopwatch event named after
//! the resolver, in the `controller.argument_value_resolver` category.
//!
//! PHP's `resolve()` is a generator: its event starts when the caller
//! reads the first value and stops once the caller has read them all
//! ([`ValueResolverInterface::resolve_lazily`]). The event is not stopped
//! when the inner resolver throws, or when the caller stops reading
//! early, as upstream has no `finally`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/TraceableValueResolver.php Controller/ArgumentResolver/TraceableSourceValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_stopwatch::Stopwatch;

use crate::argument_resolver::ValueResolverInterface;
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::Throwable;

/// `TraceableSourceValueResolver::class`.
pub const SOURCE_CLASS: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\TraceableSourceValueResolver";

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

    /// `TraceableSourceValueResolver::wrap($inner, $stopwatch)` (internal):
    /// the resolver is a source when the one it times is. PHP has a class
    /// for each case; here [`ValueResolverInterface::class`] tells which.
    pub fn wrap(
        inner: Arc<dyn ValueResolverInterface>,
        stopwatch: Arc<Stopwatch>,
    ) -> Arc<dyn ValueResolverInterface> {
        Arc::new(Self::new(inner, stopwatch))
    }

    /// `getDecoratedResolver()` (internal): the resolver it times.
    pub fn inner(&self) -> &Arc<dyn ValueResolverInterface> {
        &self.inner
    }
}

impl ValueResolverInterface for TraceableValueResolver {
    fn class(&self) -> &str {
        if self.is_source() {
            SOURCE_CLASS
        } else {
            Self::CLASS
        }
    }

    fn is_source(&self) -> bool {
        self.inner.is_source()
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        self.resolve_lazily(request, argument).collect()
    }

    fn resolve_lazily<'a>(
        &'a self,
        request: &'a RequestHandle,
        argument: &'a ArgumentMetadata,
    ) -> Box<dyn Iterator<Item = Result<Value, Throwable>> + 'a> {
        Box::new(Timed {
            resolver: self,
            request,
            argument,
            state: State::NotStarted,
        })
    }

    fn key_name(&self) -> Option<String> {
        Some(
            self.inner
                .key_name()
                .unwrap_or_else(|| self.inner.class().to_owned()),
        )
    }
}

/// Where the generator of [`TraceableValueResolver::resolve_lazily`] is.
enum State<'a> {
    /// Its body has not run yet.
    NotStarted,
    /// It is in `yield from $this->inner->resolve(...)`.
    Delegating(Box<dyn Iterator<Item = Result<Value, Throwable>> + 'a>),
    /// It has returned or thrown.
    Done,
}

/// The generator of [`TraceableValueResolver::resolve_lazily`].
struct Timed<'a> {
    resolver: &'a TraceableValueResolver,
    request: &'a RequestHandle,
    argument: &'a ArgumentMetadata,
    state: State<'a>,
}

impl Timed<'_> {
    fn method(&self) -> String {
        format!("{}::resolve", self.resolver.inner.class())
    }
}

impl Iterator for Timed<'_> {
    type Item = Result<Value, Throwable>;

    fn next(&mut self) -> Option<Self::Item> {
        if matches!(self.state, State::NotStarted) {
            self.resolver
                .stopwatch
                .start(&self.method(), Some("controller.argument_value_resolver"));
            self.state = State::Delegating(
                self.resolver
                    .inner
                    .resolve_lazily(self.request, self.argument),
            );
        }
        let State::Delegating(inner) = &mut self.state else {
            return None;
        };
        match inner.next() {
            Some(Ok(value)) => Some(Ok(value)),
            Some(Err(thrown)) => {
                // The exception leaves the generator before stop().
                self.state = State::Done;
                Some(Err(thrown))
            }
            None => {
                self.state = State::Done;
                // The event was started above: stop() cannot fail.
                let _ = self.resolver.stopwatch.stop(&self.method());
                None
            }
        }
    }
}
