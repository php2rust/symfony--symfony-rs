//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\TraceableValueResolver.php:
//! times each `resolve()` of the inner resolver as a
//! `command.argument_value_resolver` stopwatch event named
//! `<class>::resolve`.
//!
//! Upstream's `resolve()` is a generator: its event starts when the
//! caller reads the first value, and its `finally` stops it when the
//! inner resolver is done, throws, or the caller drops the generator
//! after it started ([`ValueResolverInterface::resolve_lazily`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/TraceableValueResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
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

    /// `getDecoratedResolver()`: the resolver it times.
    pub fn get_decorated_resolver(&self) -> &Arc<dyn ValueResolverInterface> {
        &self.inner
    }
}

impl ValueResolverInterface for TraceableValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn decorated_class(&self) -> &str {
        self.inner.class()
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
        let resolved = self
            .inner
            .resolve_lazily(argument_name, input, member)
            .collect();
        // finally: the event was just started, stop() cannot fail.
        let _ = self.stopwatch.stop(&method);
        resolved
    }

    fn resolve_lazily<'a>(
        &'a self,
        argument_name: &'a str,
        input: &'a Input,
        member: &'a ReflectionMember<'a>,
    ) -> Box<dyn Iterator<Item = Result<Value>> + 'a> {
        Box::new(Timed {
            resolver: self,
            argument_name,
            input,
            member,
            state: State::NotStarted,
        })
    }
}

/// Where the generator of [`TraceableValueResolver::resolve_lazily`] is.
enum State<'a> {
    /// Its body has not run yet.
    NotStarted,
    /// It is in `yield from $this->inner->resolve(...)`.
    Delegating(Box<dyn Iterator<Item = Result<Value>> + 'a>),
    /// It has left its `try`.
    Done,
}

/// The generator of [`TraceableValueResolver::resolve_lazily`].
struct Timed<'a> {
    resolver: &'a TraceableValueResolver,
    argument_name: &'a str,
    input: &'a Input,
    member: &'a ReflectionMember<'a>,
    state: State<'a>,
}

impl Timed<'_> {
    /// The `finally` block: stops the event once.
    fn finish(&mut self) {
        if matches!(self.state, State::Delegating(_)) {
            self.state = State::Done;
            let method = format!("{}::resolve", self.resolver.inner.class());
            // The event was started when the body began: stop() cannot fail.
            let _ = self.resolver.stopwatch.stop(&method);
        }
    }
}

impl Iterator for Timed<'_> {
    type Item = Result<Value>;

    fn next(&mut self) -> Option<Self::Item> {
        if matches!(self.state, State::NotStarted) {
            let method = format!("{}::resolve", self.resolver.inner.class());
            self.resolver
                .stopwatch
                .start(&method, Some("command.argument_value_resolver"));
            self.state = State::Delegating(self.resolver.inner.resolve_lazily(
                self.argument_name,
                self.input,
                self.member,
            ));
        }
        let State::Delegating(inner) = &mut self.state else {
            return None;
        };
        match inner.next() {
            Some(Ok(value)) => Some(Ok(value)),
            Some(Err(error)) => {
                self.finish();
                Some(Err(error))
            }
            None => {
                self.finish();
                None
            }
        }
    }
}

/// A generator destroyed inside its `try` runs its `finally`.
impl Drop for Timed<'_> {
    fn drop(&mut self) {
        self.finish();
    }
}
