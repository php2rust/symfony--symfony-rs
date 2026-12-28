//! What a bridge adds to `KeyManagementBundle`.
//!
//! PHP's bundle looks for the compiler passes of the bridges with
//! `class_exists()`. A bridge depends on this crate, so here it declares
//! its passes to the application's class registry
//! ([`BridgePass::register`]), and the bundle finds them there.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::service::{Service, add_class};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::compiler::{CompilerPassInterface, Pass};
use symfony_dependency_injection::container_builder::AttributeConfigurator;

/// `RegisterFlysystemStoragesPass::class`.
pub const FLYSYSTEM_STORAGES_PASS: &str = "Symfony\\Component\\KeyManagement\\Bridge\\Flysystem\\DependencyInjection\\RegisterFlysystemStoragesPass";
/// `RegisterBlindIndexesPass::class`.
pub const BLIND_INDEXES_PASS: &str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\DependencyInjection\\RegisterBlindIndexesPass";
/// `RegisterEncryptedColumnsPass::class`.
pub const ENCRYPTED_COLUMNS_PASS: &str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\DependencyInjection\\RegisterEncryptedColumnsPass";

/// A compiler pass of a bridge, as the class registry holds it.
#[derive(Clone)]
pub struct BridgePass {
    pass: fn() -> Pass,
    autoconfigure: Option<AttributeConfigurator>,
}

impl fmt::Debug for BridgePass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BridgePass").finish_non_exhaustive()
    }
}

impl BridgePass {
    /// A pass that `T::default()` makes.
    #[must_use]
    pub fn new<T: CompilerPassInterface + Default + 'static>() -> Self {
        Self {
            pass: || Pass::new(T::default()),
            autoconfigure: None,
        }
    }

    /// The static method `autoconfigure()` of the pass.
    #[must_use]
    pub fn with_autoconfigure(mut self, configurator: AttributeConfigurator) -> Self {
        self.autoconfigure = Some(configurator);
        self
    }

    /// Declares the pass as the class `class`.
    pub fn register(self, registry: &mut ClassRegistry, class: &'static str) {
        add_class(registry, class, &[], move |_| {
            Ok(Service::new(class, self.clone()).into_value())
        });
    }

    /// The pass that a bridge declared as `class`.
    ///
    /// # Errors
    ///
    /// What a constructor of the application for `class` throws.
    pub fn of(registry: &ClassRegistry, class: &str) -> Result<Option<Self>> {
        let Some(constructor) = registry
            .class(class)
            .and_then(|class| class.constructor.clone())
        else {
            return Ok(None);
        };
        let pass = constructor.call(&PhpArray::new())?;
        Ok(Service::<Self>::of(&pass).cloned())
    }

    /// `new $class()`.
    #[must_use]
    pub fn new_pass(&self) -> Pass {
        (self.pass)()
    }

    /// `$class::autoconfigure(...)`.
    #[must_use]
    pub fn autoconfigure(&self) -> Option<AttributeConfigurator> {
        self.autoconfigure.as_ref().map(Arc::clone)
    }
}
