//! Ports of Symfony\Component\HttpKernel\Tests\DependencyInjection\ServicesResetterTest.php
//! and ResettableServicePassTest.php: the deprecated classes extend the
//! dependency-injection ones (`is_subclass_of()` read from the class
//! registry http-kernel fills).
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/ServicesResetterTest.php Tests/DependencyInjection/ResettableServicePassTest.php

use rstest::rstest;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_kernel::dependency_injection::{resettable_service_pass, services_resetter};

/// `is_subclass_of($class, $parent)`.
fn is_subclass_of(class: &str, parent: &str) -> bool {
    let mut registry = ClassRegistry::new();
    symfony_http_kernel::services::register_classes(&mut registry);
    !class.eq_ignore_ascii_case(parent) && registry.is_a(class, parent)
}

#[rstest]
#[case::services_resetter(
    services_resetter::CLASS,
    "Symfony\\Component\\DependencyInjection\\ServicesResetter"
)]
#[case::resettable_service_pass(
    resettable_service_pass::CLASS,
    "Symfony\\Component\\DependencyInjection\\Compiler\\ResettableServicePass"
)]
fn testDeprecatedClassExtendsNewClass(#[case] class: &str, #[case] base: &str) {
    assert!(is_subclass_of(class, base));
}
