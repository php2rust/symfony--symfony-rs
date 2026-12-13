//! Port of Symfony\Component\HttpKernel\DependencyInjection\ResettableServicePass.php:
//! the deprecated `HttpKernel` name of the dependency-injection
//! `ResettableServicePass`.
//!
//! PHP triggers the deprecation when the class file loads; here
//! [`ResettableServicePass::new`] triggers it. [`register_classes`] gives
//! a class registry the class, a subclass of the dependency-injection
//! one.
//!
//! Upstream: symfony/http-kernel DependencyInjection/ResettableServicePass.php

use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::{
    CompilerPassInterface, ResettableServicePass as BaseResettableServicePass,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;

/// `Symfony\Component\HttpKernel\DependencyInjection\ResettableServicePass`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpKernel\\DependencyInjection\\ResettableServicePass";

/// `Symfony\Component\DependencyInjection\Compiler\ResettableServicePass`.
const BASE_CLASS: &str = "Symfony\\Component\\DependencyInjection\\Compiler\\ResettableServicePass";

/// `ResettableServicePass`: deprecated since Symfony 8.1, use the
/// dependency-injection one instead.
#[derive(Debug, Clone, Copy)]
pub struct ResettableServicePass(BaseResettableServicePass);

impl ResettableServicePass {
    /// `new ResettableServicePass()`; triggers the class's deprecation.
    pub fn new() -> Self {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/http-kernel",
            b"8.1",
            format!("The \"{CLASS}\" class is deprecated, use \"{BASE_CLASS}\" from the DependencyInjection component instead.").as_bytes(),
        );
        Self(BaseResettableServicePass)
    }
}

impl Default for ResettableServicePass {
    fn default() -> Self {
        Self::new()
    }
}

impl CompilerPassInterface for ResettableServicePass {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        self.0.process(container)
    }
}

/// The class for a container's class registry: `class
/// ResettableServicePass extends BaseResettableServicePass`.
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(CLASS).is_none() {
        registry.add_class(ClassMetadata::class(CLASS).with_parent(BASE_CLASS));
    }
}
