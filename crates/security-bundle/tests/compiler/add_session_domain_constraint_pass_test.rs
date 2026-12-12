//! Port of Symfony\Bundle\SecurityBundle\Tests\DependencyInjection\Compiler\AddSessionDomainConstraintPassTest.php.
//!
//! The other tests redirect through a booted `security.http_utils`, which
//! needs the run-time services (not ported yet).
//!
//! Upstream: symfony/security-bundle Tests/DependencyInjection/Compiler/AddSessionDomainConstraintPassTest.php

use php_value::{Value, php_array};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_security_bundle::dependency_injection::compiler::AddSessionDomainConstraintPass;

const HTTP_UTILS: &str = "Symfony\\Component\\Security\\Http\\HttpUtils";

#[test]
fn testNoSessionInjectsCurrentHostConstraint() {
    let mut container = ContainerBuilder::new();
    container
        .register("security.http_utils", Some(HTTP_UTILS))
        .unwrap();

    AddSessionDomainConstraintPass::new()
        .process(&mut container)
        .unwrap();

    let arguments = container
        .get_definition("security.http_utils")
        .unwrap()
        .arguments();
    assert!(
        Value::Array(arguments)
            .identical(&Value::Array(php_array!["{^https?://%%s$}i", Value::Null]))
    );
}
