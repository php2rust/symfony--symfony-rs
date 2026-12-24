//! Port of Symfony\Component\VarDumper\Dumper\ContextualizedDumper.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/var-dumper Dumper/ContextualizedDumper.php

use std::panic::Location;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use super::abstract_dumper::DataDumperInterface;
use super::context_provider::{ContextProviderInterface, with_dump_location};
use crate::cloner::data::Data;

/// `ContextualizedDumper`: the data with each provider's context (by the
/// provider's class), dumped by the wrapped dumper.
pub struct ContextualizedDumper {
    wrapped_dumper: Box<dyn DataDumperInterface + Send>,
    context_providers: Vec<Box<dyn ContextProviderInterface>>,
}

impl std::fmt::Debug for ContextualizedDumper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContextualizedDumper")
            .finish_non_exhaustive()
    }
}

impl ContextualizedDumper {
    /// `new ContextualizedDumper($wrappedDumper, $contextProviders)`.
    pub fn new(
        wrapped_dumper: Box<dyn DataDumperInterface + Send>,
        context_providers: Vec<Box<dyn ContextProviderInterface>>,
    ) -> Self {
        Self {
            wrapped_dumper,
            context_providers,
        }
    }

    /// The data with the providers' context.
    fn contextualize(&self, data: &Data) -> Data {
        let mut context: PhpArray = data.get_context().clone();
        for provider in &self.context_providers {
            let value = provider.get_context().map_or(Value::Null, Value::Array);
            context.insert(provider.class(), value);
        }
        data.with_context(context)
    }
}

impl DataDumperInterface for ContextualizedDumper {
    /// `dump($data)`; the caller is the place `SourceContextProvider`
    /// reports.
    #[track_caller]
    fn dump(&mut self, data: &Data, return_dump: bool) -> Result<Option<PhpString>, Thrown> {
        let data = with_dump_location(Location::caller(), || self.contextualize(data));
        self.wrapped_dumper.dump(&data, return_dump)
    }
}
