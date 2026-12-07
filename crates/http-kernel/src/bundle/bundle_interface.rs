//! Port of Symfony\Component\HttpKernel\Bundle\BundleInterface.php: the
//! `DependencyInjection` component's `BundleInterface` with the bundle's
//! namespace.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Bundle/BundleInterface.php

use symfony_dependency_injection::kernel::BundleInterface as BaseBundleInterface;

/// `BundleInterface`.
pub trait BundleInterface: BaseBundleInterface {
    /// `getNamespace()`: the namespace of the bundle's class.
    fn get_namespace(&self) -> String;
}

/// `false === ($pos = strrpos($class, '\\')) ? '' : substr($class, 0,
/// $pos)`: the namespace of a class name.
pub(crate) fn namespace_of(class: &str) -> String {
    class
        .rfind('\\')
        .map_or_else(String::new, |pos| class[..pos].to_owned())
}
