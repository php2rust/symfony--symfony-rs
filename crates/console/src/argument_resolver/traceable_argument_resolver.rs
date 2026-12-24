//! Port of Symfony\Component\Console\ArgumentResolver\TraceableArgumentResolver.php:
//! times `getArguments()` as the `command.get_arguments` stopwatch event,
//! stopped also when the resolver throws.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/TraceableArgumentResolver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_stopwatch::Stopwatch;

use super::argument_resolver::ArgumentResolverInterface;
use crate::command::invokable_command::Function;
use crate::exception::Result;
use crate::input::input::Input;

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
    /// `TraceableArgumentResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\TraceableArgumentResolver";

    /// `new TraceableArgumentResolver($resolver, $stopwatch)`.
    pub fn new(resolver: Arc<dyn ArgumentResolverInterface>, stopwatch: Arc<Stopwatch>) -> Self {
        Self {
            resolver,
            stopwatch,
        }
    }
}

impl ArgumentResolverInterface for TraceableArgumentResolver {
    fn get_arguments(&self, input: &Input, command: &Function) -> Result<Vec<Value>> {
        let e = self.stopwatch.start("command.get_arguments", None);
        let arguments = self.resolver.get_arguments(input, command);
        // The event was just started: stop() cannot fail.
        let _ = e.stop();
        arguments
    }
}
