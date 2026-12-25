//! Port of Symfony\Component\HttpKernel\DependencyInjection\ServicesResetter.php
//! and ServicesResetterInterface.php: the deprecated `HttpKernel` names
//! of the dependency-injection services resetter and its interface.
//!
//! The Rust types are the dependency-injection ones (re-exported);
//! [`register_classes`] gives a class registry the deprecated names, which
//! are aliases of the dependency-injection ones.
//!
//! Upstream: symfony/http-kernel DependencyInjection/ServicesResetter.php DependencyInjection/ServicesResetterInterface.php

use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::services_resetter::{
    SERVICES_RESETTER_CLASS as BASE_CLASS, SERVICES_RESETTER_INTERFACE as BASE_INTERFACE,
};
pub use symfony_dependency_injection::services_resetter::{
    ServicesResetter, ServicesResetterInterface,
};

/// `Symfony\Component\HttpKernel\DependencyInjection\ServicesResetter`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\DependencyInjection\\ServicesResetter";

/// `Symfony\Component\HttpKernel\DependencyInjection\ServicesResetterInterface`.
pub const INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\DependencyInjection\\ServicesResetterInterface";

/// What the first use of the interface's deprecated name triggers.
pub fn trigger_interface_deprecation() {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/http-kernel",
        b"8.1",
        format!("The \"{INTERFACE}\" interface is deprecated, use \"{BASE_INTERFACE}\" from the DependencyInjection component instead.").as_bytes(),
    );
}

/// What the first use of the class's deprecated name triggers.
pub fn trigger_class_deprecation() {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/http-kernel",
        b"8.1",
        format!("The \"{CLASS}\" class is deprecated, use \"{BASE_CLASS}\" from the DependencyInjection component instead.").as_bytes(),
    );
}

/// The deprecated names for a container's class registry, as
/// `class_alias()` declares them.
pub fn register_classes(registry: &mut ClassRegistry) {
    registry
        .add_class_alias(BASE_INTERFACE, INTERFACE)
        .add_class_alias(BASE_CLASS, CLASS);
}
