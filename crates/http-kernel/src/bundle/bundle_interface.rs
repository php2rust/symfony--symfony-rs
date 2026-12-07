//! Port of Symfony\Component\HttpKernel\Bundle\BundleInterface.php: the
//! `DependencyInjection` component's `BundleInterface` with the bundle's
//! namespace.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Bundle/BundleInterface.php

use symfony_dependency_injection::kernel::BundleInterface as BaseBundleInterface;

/// `Symfony\Component\HttpKernel\Bundle\BundleInterface`.
pub const BUNDLE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\Bundle\\BundleInterface";

/// The parents and interfaces of `Bundle` (and so of `AbstractBundle`).
pub(crate) const BUNDLE_PARENTS: [&str; 6] = [
    "Symfony\\Component\\HttpKernel\\Bundle\\Bundle",
    BUNDLE_INTERFACE,
    "Symfony\\Component\\DependencyInjection\\Kernel\\AbstractBundle",
    "Symfony\\Component\\DependencyInjection\\Kernel\\BundleInterface",
    "Symfony\\Component\\DependencyInjection\\Extension\\ConfigurableExtensionInterface",
    "Symfony\\Component\\Config\\Definition\\ConfigurableInterface",
];

/// `$class` is one of `classes`, as PHP compares class names.
pub(crate) fn is_one_of(class: &str, classes: &[&str]) -> bool {
    let class = class.trim_start_matches('\\');
    classes.iter().any(|c| c.eq_ignore_ascii_case(class))
}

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
