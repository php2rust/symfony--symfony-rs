//! Port of Symfony\Component\VarDumper\Dumper\ContextProvider\ContextProviderInterface.php:
//! what a context provider gives, and the source location `dump()` was
//! called from (what `SourceContextProvider` reads from PHP's backtrace).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! `RequestContextProvider` is in symfony-http-kernel (`request_context_provider`):
//! var-dumper cannot depend on http-foundation, which depends on it
//! through console.
//!
//! Upstream: symfony/var-dumper Dumper/ContextProvider/ContextProviderInterface.php

use std::cell::Cell;
use std::panic::Location;

use php2rs_compatibility_tools::value::PhpArray;

pub mod cli_context_provider;
pub mod source_context_provider;

/// `ContextProviderInterface`.
pub trait ContextProviderInterface: Send + Sync {
    /// The provider's class name (`$contextProvider::class`), the key
    /// `ContextualizedDumper` stores its context under.
    fn class(&self) -> &str;

    /// `getContext()`: `None` is PHP's `null`.
    fn get_context(&self) -> Option<PhpArray>;
}

thread_local! {
    static DUMP_LOCATION: Cell<Option<&'static Location<'static>>> = const { Cell::new(None) };
}

/// Runs `f` with `location` as the place `dump()` was called from (Rust
/// has no PHP backtrace: `VarDumper::dump()` and
/// `ContextualizedDumper::dump()` record their caller this way).
pub fn with_dump_location<R>(location: &'static Location<'static>, f: impl FnOnce() -> R) -> R {
    let previous = DUMP_LOCATION.with(|l| l.replace(Some(location)));
    let result = f();
    DUMP_LOCATION.with(|l| l.set(previous));
    result
}

/// The place `dump()` was called from, if one is recorded.
pub fn dump_location() -> Option<&'static Location<'static>> {
    DUMP_LOCATION.with(Cell::get)
}
