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

/// `Symfony\Component\DependencyInjection\Kernel\FileLocator`.
pub const CLASS: &str = "Symfony\\Component\\DependencyInjection\\Kernel\\FileLocator";

/// The kernel a locator asks: a Rust kernel, or the `kernel` service's
/// PHP object (`$kernel->locateResource()`).
#[derive(Clone)]
enum Kernel {
    Interface(Arc<dyn KernelInterface>),
    Object(php2rs_compatibility_tools::value::value::Object),
}

impl Kernel {
    fn locate_resource(&self, name: &str) -> Result<String, ConfigError> {
        match self {
            Self::Interface(kernel) => kernel
                .locate_resource(name)
                .map_err(|e| to_config_error(&e)),
            Self::Object(kernel) => kernel
                .call_method(
                    "locateResource",
                    &[php2rs_compatibility_tools::value::Value::from(name)],
                )
                .unwrap_or_else(|| {
                    Err(php2rs_compatibility_tools::value::value::Thrown::new(
                        "Error",
                        format!(
                            "Call to undefined method {}::locateResource()",
                            kernel.class()
                        ),
                        0,
                    ))
                })
                .map(|path| {
                    path.to_php_string()
                        .map_or_default(|s| s.to_string_lossy().into_owned())
                })
                .map_err(|e| {
                    ConfigError::new(
                        symfony_config::Class::Other {
                            class: e.class.clone(),
                            exception: true,
                        },
                        e.message.as_bytes().to_vec(),
                    )
                }),
        }
    }
}

/// `Kernel\FileLocator`.
pub struct FileLocator {
    kernel: Kernel,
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
            kernel: Kernel::Interface(kernel),
            base: BaseFileLocator::default(),
        }
    }

    /// `new FileLocator($kernel)` for the `kernel` service's object.
    pub fn of_object(kernel: php2rs_compatibility_tools::value::value::Object) -> Self {
        Self {
            kernel: Kernel::Object(kernel),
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
                .locate_resource(&String::from_utf8_lossy(file))?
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

/// `new FileLocator($kernel)` for a container's class registry: the
/// `file_locator` service, a [`FileLocatorObject`] that asks the
/// `kernel` service's object. The metadata the registry already has is
/// kept.
///
/// [`FileLocatorObject`]: symfony_config::file_locator_object::FileLocatorObject
pub fn register_classes(registry: &mut crate::class_metadata::ClassRegistry) {
    let class = registry
        .class(CLASS)
        .map_or_else(
            || crate::class_metadata::ClassMetadata::class(CLASS),
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let kernel = arguments
                .get(&php2rs_compatibility_tools::value::Key::Int(0))
                .or_else(|| arguments.get(&php2rs_compatibility_tools::value::Key::from("kernel")))
                .cloned()
                .unwrap_or_default();
            let php2rs_compatibility_tools::value::Value::Object(kernel) = kernel else {
                return Err(crate::Error::new(
                    crate::ErrorKind::Other("TypeError".to_owned()),
                    format!(
                        "{CLASS}::__construct(): Argument #1 ($kernel) must be of type Symfony\\Component\\DependencyInjection\\Kernel\\KernelInterface, {} given",
                        kernel.debug_type()
                    ),
                ));
            };
            Ok(symfony_config::file_locator_object::FileLocatorObject::value(
                CLASS,
                Arc::new(FileLocator::of_object(kernel)),
            ))
        });
    registry.add_class(class);
}
