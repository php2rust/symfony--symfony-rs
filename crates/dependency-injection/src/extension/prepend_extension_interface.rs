//! Port of Symfony\Component\DependencyInjection\Extension\PrependExtensionInterface.php:
//! an extension that prepends configuration to other extensions before
//! any of them is loaded.
//!
//! `ContainerBuilder` asks an extension for it through
//! [`ExtensionInterface::prepend`](super::ExtensionInterface::prepend)
//! (PHP's `instanceof`); this trait is the interface itself, for code
//! that calls `prepend()` on an extension it knows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Extension/PrependExtensionInterface.php

use crate::container_builder::ContainerBuilder;
use crate::exception::Result;

/// `PrependExtensionInterface::class`.
pub const PREPEND_EXTENSION_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Extension\\PrependExtensionInterface";

/// `PrependExtensionInterface`.
pub trait PrependExtensionInterface {
    /// `prepend($container)`: allows an extension to prepend the
    /// extension configurations.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()>;
}
