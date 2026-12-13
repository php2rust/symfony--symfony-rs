//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\TraceableValueResolver.php:
//! times each `resolve()` of the inner resolver as a
//! `command.argument_value_resolver` stopwatch event named
//! `<class>::resolve`.
//!
//! Upstream's `resolve()` is a generator, so its event stays started
//! while the caller iterates; here a resolver gives its values at once,
//! so the event is stopped when they are made.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/TraceableValueResolver.php

use std::sync::Arc;

use php_value::Value;
use symfony_stopwatch::Stopwatch;

use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::Result;
use crate::input::input::Input;

/// `TraceableValueResolver`.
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
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\TraceableValueResolver";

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
        argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        let method = format!("{}::resolve", self.inner.class());
        self.stopwatch
            .start(&method, Some("command.argument_value_resolver"));

        let resolved = self.inner.resolve(argument_name, input, member);
        // The event was just started: stop() cannot fail.
        let _ = self.stopwatch.stop(&method);
        resolved
    }
}
