//! Port of Symfony\Bundle\FrameworkBundle\Command\BuildDebugContainerTrait.php:
//! the container builder of the debug commands, built again from the
//! kernel.
//!
//! The kernel dumps no container here (`debug.container.dump`: the
//! compiled container is the kernel's own builder), so the container is
//! always built again as when the dumped one is not fresh: the bundles
//! are initialized again, the container is built and compiled without
//! the removing passes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Command/BuildDebugContainerTrait.php

use php_value::value::Thrown;
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::loader::{SharedContainer, lock};
use symfony_http_kernel::kernel::KernelInterface;

use super::di_error;

/// `trait BuildDebugContainerTrait`: its `$container`.
#[derive(Default)]
pub struct BuildDebugContainer {
    container: Option<SharedContainer>,
}

impl std::fmt::Debug for BuildDebugContainer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuildDebugContainer")
            .field("built", &self.container.is_some())
            .finish()
    }
}

/// PHP's `\Error` for a kernel method that `kernel` does not have.
fn undefined_method(method: &str) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        "Error",
        format!("Call to undefined method {method}()"),
        0,
    ))
}

impl BuildDebugContainer {
    /// `getContainerBuilder($kernel)`: the container builder, built and
    /// compiled once (`initializeBundles()`, `buildContainer()`, no
    /// removing passes, `compile()`).
    pub fn get_container_builder(
        &mut self,
        kernel: &dyn KernelInterface,
    ) -> Result<SharedContainer> {
        if let Some(container) = &self.container {
            return Ok(container.clone());
        }

        kernel
            .initialize_bundles()
            .ok_or_else(|| undefined_method("initializeBundles"))?
            .map_err(|e| di_error(&e))?;
        let container = kernel
            .build_container()
            .ok_or_else(|| undefined_method("buildContainer"))?
            .map_err(|e| di_error(&e))?;
        {
            let mut builder = lock(&container);
            builder
                .get_compiler_pass_config()
                .set_removing_passes(Vec::new());
            builder
                .get_compiler_pass_config()
                .set_after_removing_passes(Vec::new());
            builder.compile(false).map_err(|e| di_error(&e))?;
        }

        self.container = Some(container.clone());
        Ok(container)
    }
}
