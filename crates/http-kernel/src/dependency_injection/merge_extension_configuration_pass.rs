//! Port of Symfony\Component\HttpKernel\DependencyInjection\MergeExtensionConfigurationPass.php:
//! the deprecated subclass of the `DependencyInjection` component's
//! `MergeExtensionConfigurationPass`.
//!
//! PHP triggers the deprecation when the file is loaded, which is once,
//! the first time the class is used; here it is the first time one is
//! made in the process.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/MergeExtensionConfigurationPass.php

use std::sync::Once;

use symfony_dependency_injection::compiler::{
    CompilerPassInterface, MergeExtensionConfigurationPass as BaseMergeExtensionConfigurationPass,
};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_deprecation_contracts::trigger_deprecation;

/// `class MergeExtensionConfigurationPass extends BaseMergeExtensionConfigurationPass`.
#[derive(Debug, Clone)]
pub struct MergeExtensionConfigurationPass(BaseMergeExtensionConfigurationPass);

static LOADED: Once = Once::new();

impl MergeExtensionConfigurationPass {
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\MergeExtensionConfigurationPass";

    /// `new MergeExtensionConfigurationPass($extensions)`: the aliases of
    /// the extensions to load when no configuration is given for them.
    #[deprecated(
        since = "8.1.0",
        note = "use symfony_dependency_injection's MergeExtensionConfigurationPass instead"
    )]
    pub fn new(extensions: Vec<String>) -> Self {
        LOADED.call_once(|| {
            trigger_deprecation(
                b"symfony/http-kernel",
                b"8.1",
                br#"The "Symfony\Component\HttpKernel\DependencyInjection\MergeExtensionConfigurationPass" class is deprecated, use "Symfony\Component\DependencyInjection\Compiler\MergeExtensionConfigurationPass" from the DependencyInjection component instead."#,
            );
        });
        Self(BaseMergeExtensionConfigurationPass::with_extensions(
            extensions,
        ))
    }
}

impl CompilerPassInterface for MergeExtensionConfigurationPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        self.0.process(container)
    }
}
