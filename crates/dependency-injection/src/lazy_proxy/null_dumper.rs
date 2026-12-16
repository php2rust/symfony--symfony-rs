//! Port of Symfony\Component\DependencyInjection\LazyProxy\PhpDumper\NullDumper.php:
//! the dumper that makes no definition lazy.
//!
//! `getProxyFactoryCode()` and `getProxyCode()` give empty PHP text; the
//! Rust emitter writes no PHP, so they are not ported.
//!
//! Upstream: symfony/dependency-injection LazyProxy/PhpDumper/NullDumper.php

use super::{DumperInterface, ProxyKind};
use crate::definition::Definition;
use crate::exception::Result;

/// `NullDumper`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullDumper;

impl DumperInterface for NullDumper {
    fn is_proxy_candidate(
        &self,
        _definition: &Definition,
        _id: Option<&str>,
    ) -> Result<Option<ProxyKind>> {
        Ok(None)
    }
}
