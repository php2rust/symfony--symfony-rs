//! Port of Symfony\Component\HttpKernel\DependencyInjection\ServicesResetter.php
//! and ServicesResetterInterface.php: the deprecated `HttpKernel` names
//! of the dependency-injection services resetter and its interface.
//!
//! The Rust types are the dependency-injection ones (re-exported);
//! [`register_classes`] gives a class registry the deprecated class and
//! interface, which extend the dependency-injection ones, and
//! [`trigger_deprecations`] triggers what loading their files triggers.
//!
//! Upstream: symfony/http-kernel DependencyInjection/ServicesResetter.php DependencyInjection/ServicesResetterInterface.php

use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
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

/// What loading the class and interface files triggers.
pub fn trigger_deprecations() {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/http-kernel",
        b"8.1",
        format!("The \"{INTERFACE}\" interface is deprecated, use \"{BASE_INTERFACE}\" from the DependencyInjection component instead.").as_bytes(),
    );
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/http-kernel",
        b"8.1",
        format!("The \"{CLASS}\" class is deprecated, use \"{BASE_CLASS}\" from the DependencyInjection component instead.").as_bytes(),
    );
}

/// The interface and the final class for a container's class registry:
/// `interface ServicesResetterInterface extends BaseServicesResetterInterface`,
/// `final class ServicesResetter extends BaseServicesResetter implements
/// ServicesResetterInterface`.
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(INTERFACE).with_interfaces(&[BASE_INTERFACE]));
    }
    if registry.class(CLASS).is_none() {
        let mut class = ClassMetadata::class(CLASS)
            .with_parent(BASE_CLASS)
            .with_interfaces(&[INTERFACE]);
        class.is_final = true;
        registry.add_class(class);
    }
}
