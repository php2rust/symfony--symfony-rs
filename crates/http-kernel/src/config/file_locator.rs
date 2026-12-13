//! Port of Symfony\Component\HttpKernel\Config\FileLocator.php: the
//! deprecated `HttpKernel` name of the dependency-injection kernel file
//! locator.
//!
//! PHP triggers the deprecation when the class file loads; here
//! [`FileLocator::new`] triggers it. [`register_classes`] gives a class
//! registry the class, a subclass of the dependency-injection one.
//!
//! Upstream: symfony/http-kernel Config/FileLocator.php

use std::ops::Deref;
use std::sync::Arc;

use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::{Error as ConfigError, Located};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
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
        trigger();
        Self(BaseFileLocator::new(kernel))
    }
}

/// What loading `Config/FileLocator.php` triggers.
fn trigger() {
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

/// The class for a container's class registry: `class FileLocator extends
/// BaseFileLocator`.
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(CLASS).is_none() {
        registry.add_class(ClassMetadata::class(CLASS).with_parent(BASE_CLASS));
    }
}
