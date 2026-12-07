//! Port of Symfony\Component\DependencyInjection\Kernel\FileLocator.php:
//! a file locator that resolves `@BundleName/...` resources through the
//! kernel.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/FileLocator.php

use std::fmt;
use std::sync::Arc;

use symfony_config::file_locator::FileLocatorInterface;
use symfony_config::{Error as ConfigError, FileLocator as BaseFileLocator, Located};

use crate::kernel::KernelInterface;
use crate::loader::to_config_error;

/// `Kernel\FileLocator`.
pub struct FileLocator {
    kernel: Arc<dyn KernelInterface>,
    base: BaseFileLocator,
}

impl fmt::Debug for FileLocator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileLocator")
    }
}

impl FileLocator {
    /// `new FileLocator($kernel)`: no paths of its own.
    pub fn new(kernel: Arc<dyn KernelInterface>) -> Self {
        Self {
            kernel,
            base: BaseFileLocator::default(),
        }
    }
}

impl FileLocatorInterface for FileLocator {
    /// `locate($file, $currentPath, $first)`: `@...` names through
    /// `$kernel->locateResource()`, the others as the base locator does.
    fn locate(
        &self,
        file: &[u8],
        current_path: Option<&[u8]>,
        first: bool,
    ) -> Result<Located, ConfigError> {
        if file.first() == Some(&b'@') {
            let resource = self
                .kernel
                .locate_resource(&String::from_utf8_lossy(file))
                .map_err(|e| to_config_error(&e))?
                .into_bytes();

            return Ok(if first {
                Located::Path(resource)
            } else {
                Located::Paths(vec![resource])
            });
        }

        self.base.locate(file, current_path, first)
    }
}
