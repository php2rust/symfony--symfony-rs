//! Port of Symfony\Bridge\Doctrine\Tests\DependencyInjection\CompilerPass\RegisterMappingsPassTest.
//!
//! `ConcreteMappingsPass` (an empty subclass) is the pass built with its
//! class name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Tests/DependencyInjection/CompilerPass/RegisterMappingsPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_bridge::dependency_injection::compiler_pass::RegisterMappingsPass;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::ErrorKind;
use symfony_dependency_injection::{ContainerBuilder, Definition, Result};

/// `process($container, $managerParamNames)`.
fn process(container: &mut ContainerBuilder, manager_param_names: &[&str]) -> Result<()> {
    let mut pass = RegisterMappingsPass::new(
        "Symfony\\Bridge\\Doctrine\\Tests\\DependencyInjection\\CompilerPass\\ConcreteMappingsPass",
        Value::from(Definition::new(Some("\\stdClass"), PhpArray::new())),
        Vec::new(),
        manager_param_names
            .iter()
            .map(|p| (*p).to_owned())
            .collect(),
        "some.%s.metadata_driver",
        None,
    );

    pass.process(container)
}

#[test]
fn testNoDriverParmeterException() {
    let mut container = ContainerBuilder::new();

    let error = process(&mut container, &["manager.param.one", "manager.param.two"]).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::InvalidArgument),
        "{error}"
    );
    assert!(
        error.to_string().contains(
            "Could not find the manager name parameter in the container. Tried the following parameter names: \"manager.param.one\", \"manager.param.two\""
        ),
        "{error}"
    );
}
