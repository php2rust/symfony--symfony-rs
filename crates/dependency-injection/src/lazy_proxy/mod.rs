//! Port of Symfony\Component\DependencyInjection\LazyProxy: the
//! instantiators that make a lazy service's proxy, and the dumpers that
//! decide whether a definition gets one and which class it has.
//!
//! The PHP text of a proxy class (`getProxyCode()`) and of its factory
//! (`getProxyFactoryCode()`) is not written: the Rust emitter replaces
//! `PhpDumper`. [`LazyServiceDumper::get_proxy_code`] gives the class
//! that text declares instead.
//!
//! Upstream: symfony/dependency-injection LazyProxy/PhpDumper/DumperInterface.php

mod instantiator;
mod lazy_service_dumper;
mod null_dumper;

pub use instantiator::{
    InstantiatorInterface, LazyServiceInstantiator, RealInstantiator, RealServiceInstantiator,
};
pub use lazy_service_dumper::{LazyServiceDumper, ProxyCode};
pub use null_dumper::NullDumper;

use crate::definition::Definition;
use crate::exception::Result;

/// How `isProxyCandidate()` makes the lazy object, through its
/// `$asGhostObject` reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyKind {
    /// A proxy that forwards to the real instance (`$asGhostObject` false).
    Proxy,
    /// A lazy ghost of the class itself (`$asGhostObject` true).
    Ghost,
}

/// `LazyProxy\PhpDumper\DumperInterface`, without its PHP text methods.
pub trait DumperInterface {
    /// `isProxyCandidate($definition, $asGhostObject, $id)`: `None` for
    /// false, else how the lazy object is made.
    fn is_proxy_candidate(
        &self,
        definition: &Definition,
        id: Option<&str>,
    ) -> Result<Option<ProxyKind>>;
}
