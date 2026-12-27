//! Port of Symfony\Bundle\TwigBundle\TwigBundle.php: the bundle, which
//! registers the Twig compiler passes and the `twig` extension.
//!
//! PHP's `Bundle::createContainerExtension()` finds
//! `Symfony\Bundle\TwigBundle\DependencyInjection\TwigExtension` by
//! name; here [`TwigBundle`] returns it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle TwigBundle.php

use std::sync::Arc;

use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_http_kernel::bundle::{Bundle, BundleSubclass};

use crate::dependency_injection::TwigExtension;
use crate::dependency_injection::compiler::{
    AttributeExtensionPass, ExtensionPass, LazyExtensionPass, RuntimeLoaderPass, SafeClassPass,
    TwigEnvironmentPass, TwigLoaderPass,
};

/// `class TwigBundle extends Bundle`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TwigBundle;

impl TwigBundle {
    /// `TwigBundle::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\TwigBundle\\TwigBundle";

    /// `new TwigBundle()`.
    pub fn new() -> Bundle<Self> {
        Bundle::new(Self::CLASS, Self)
    }
}

impl BundleSubclass for TwigBundle {
    fn file_name(&self) -> String {
        "vendor://symfony/twig-bundle/TwigBundle.php".to_owned()
    }

    fn build(bundle: &Bundle<Self>, container: &mut ContainerBuilder) -> Result<()> {
        // parent::build($container) does nothing.
        let _ = bundle;

        // ExtensionPass must be run before the FragmentRendererPass as it adds tags that are processed later
        container.add_compiler_pass(
            Pass::new(ExtensionPass::new()),
            PassType::BeforeOptimization,
            10,
        )?;
        container.add_compiler_pass(
            Pass::new(AttributeExtensionPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(TwigEnvironmentPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(TwigLoaderPass::new()),
            PassType::BeforeOptimization,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(SafeClassPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(LazyExtensionPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        container.add_compiler_pass(
            Pass::new(RuntimeLoaderPass::new()),
            PassType::BeforeRemoving,
            0,
        )?;
        Ok(())
    }

    fn create_container_extension(
        _bundle: &Bundle<Self>,
    ) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        Ok(Some(Arc::new(TwigExtension::new())))
    }
}
