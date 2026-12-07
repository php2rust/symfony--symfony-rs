//! Port of Symfony\Component\HttpKernel\Bundle\BundleAdapter.php: a
//! `DependencyInjection` component's bundle as an `HttpKernel` bundle.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Bundle/BundleAdapter.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, OnceLock};

use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::ContainerInterface;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::kernel::BundleInterface as BaseBundleInterface;

use super::bundle_interface::{BUNDLE_INTERFACE, BundleInterface, is_one_of, namespace_of};

/// `final class BundleAdapter`.
pub struct BundleAdapter {
    namespace: OnceLock<String>,
    bundle: Arc<dyn BaseBundleInterface>,
}

impl fmt::Debug for BundleAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BundleAdapter")
            .field("bundle", &self.bundle.class())
            .finish_non_exhaustive()
    }
}

impl BundleAdapter {
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Bundle\\BundleAdapter";

    /// `new BundleAdapter($bundle)`.
    pub fn new(bundle: Arc<dyn BaseBundleInterface>) -> Self {
        Self {
            namespace: OnceLock::new(),
            bundle,
        }
    }

    /// `getInnerBundle()`.
    pub fn get_inner_bundle(&self) -> Arc<dyn BaseBundleInterface> {
        self.bundle.clone()
    }
}

impl BaseBundleInterface for BundleAdapter {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn boot(&self) -> Result<()> {
        self.bundle.boot()
    }

    fn shutdown(&self) -> Result<()> {
        self.bundle.shutdown()
    }

    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        self.bundle.build(container)
    }

    fn get_container_extension(&self) -> Result<Option<Arc<dyn ExtensionInterface>>> {
        self.bundle.get_container_extension()
    }

    fn get_name(&self) -> String {
        self.bundle.get_name()
    }

    fn get_path(&self) -> String {
        self.bundle.get_path()
    }

    fn set_container(&self, container: Option<Arc<dyn ContainerInterface>>) {
        self.bundle.set_container(container);
    }

    fn instance_of(&self, class: &str) -> bool {
        is_one_of(class, &[BUNDLE_INTERFACE])
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

impl BundleInterface for BundleAdapter {
    /// The namespace of the inner bundle's class.
    fn get_namespace(&self) -> String {
        self.namespace
            .get_or_init(|| namespace_of(self.bundle.class()))
            .clone()
    }
}
