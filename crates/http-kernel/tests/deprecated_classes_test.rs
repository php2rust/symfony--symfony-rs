//! Port of Symfony\Component\HttpKernel\Tests\DependencyInjection\ResettableServicePassTest.php:
//! the deprecated class extends the dependency-injection one
//! (`is_subclass_of()` read from the class registry http-kernel fills).
//!
//! Upstream: symfony/http-kernel Tests/DependencyInjection/ResettableServicePassTest.php

use php2rs_rustfony_http_kernel::dependency_injection::resettable_service_pass;
use symfony_dependency_injection::class_metadata::ClassRegistry;

#[test]
fn testDeprecatedClassExtendsNewClass() {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_http_kernel::services::register_classes(&mut registry);
    let base = "Symfony\\Component\\DependencyInjection\\Compiler\\ResettableServicePass";

    assert_ne!(base, resettable_service_pass::CLASS);
    assert!(registry.is_a(resettable_service_pass::CLASS, base));
}
