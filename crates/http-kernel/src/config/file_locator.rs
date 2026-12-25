//! Port of Symfony\Component\HttpKernel\Config\FileLocator.php: the
//! deprecated `HttpKernel` name of the dependency-injection kernel file
//! locator.
//!
//! PHP triggers the deprecation when the deprecated name is loaded; here
//! [`FileLocator::new`] triggers it. [`register_classes`] gives a class
//! registry the name, an alias of the dependency-injection class.
//!
//! Upstream: symfony/http-kernel Config/FileLocator.php

use std::ops::Deref;
use std::sync::Arc;

use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::{Error as ConfigError, Located};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::kernel::KernelInterface;
use symfony_dependency_injection::kernel::file_locator::{
    CLASS as BASE_CLASS, FileLocator as BaseFileLocator,
};

/// `Symfony\Component\HttpKernel\Config\FileLocator`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Config\\FileLocator";

/// `FileLocator`: deprecated since Symfony 8.1, use
/// `Symfony\Component\DependencyInjection\Kernel\FileLocator` instead.
#[derive(Debug)]
pub struct FileLocator(BaseFileLocator);

impl FileLocator {
    /// `new FileLocator($kernel)`; triggers the class's deprecation.
    pub fn new(kernel: Arc<dyn KernelInterface>) -> Self {
        trigger_class_deprecation();
        Self(BaseFileLocator::new(kernel))
    }
}

/// What the first use of the deprecated name triggers.
pub fn trigger_class_deprecation() {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/http-kernel",
        b"8.1",
        format!("The \"{CLASS}\" class is deprecated, use \"{BASE_CLASS}\" instead.").as_bytes(),
    );
}

impl Deref for FileLocator {
    type Target = BaseFileLocator;

    fn deref(&self) -> &BaseFileLocator {
        &self.0
    }
}

impl FileLocatorInterface for FileLocator {
    fn locate(
        &self,
        file: &[u8],
        current_path: Option<&[u8]>,
        first: bool,
    ) -> Result<Located, ConfigError> {
        self.0.locate(file, current_path, first)
    }
}

/// The deprecated name for a container's class registry, as
/// `class_alias()` declares it.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry.add_class_alias(BASE_CLASS, CLASS);
}
