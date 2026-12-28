//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TestServiceContainerRealRefPass.php:
//! after the container is optimized, the private services locator points
//! to the services that remain (renamed or removed ones followed), and the
//! test container gets the renamed ids, the non-shared services and the
//! private shared services.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/TestServiceContainerRealRefPass.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::test_service_container_weak_ref_pass::decorator_inner;
use crate::{id_of, is_visible_id, php_error};

/// `TestServiceContainerRealRefPass`.
#[derive(Debug, Clone, Default)]
pub struct TestServiceContainerRealRefPass;

impl TestServiceContainerRealRefPass {
    /// `TestServiceContainerRealRefPass::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\TestServiceContainerRealRefPass";

    /// `new TestServiceContainerRealRefPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `(string) $argument->getValues()[0]` of a service closure argument.
fn closure_target(argument: &Value) -> Result<(ServiceClosureArgument, String)> {
    let closure = ServiceClosureArgument::from_value(argument).ok_or_else(|| {
        php_error(format!(
            "Call to a member function getValues() on {}",
            argument.value_name()
        ))
    })?;
    let target = id_of(&closure.value());
    Ok((closure, target))
}

/// `$definitions[$id]`, or PHP's error for a method called on the `null`
/// a missing key gives.
fn definition<'a>(
    definitions: &'a symfony_dependency_injection::IdMap<Definition>,
    id: &str,
    method: &str,
) -> Result<&'a Definition> {
    definitions
        .get(id)
        .ok_or_else(|| php_error(format!("Call to a member function {method}() on null")))
}

impl CompilerPassInterface for TestServiceContainerRealRefPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("test.private_services_locator") {
            return Ok(());
        }

        let private_container = container.get_definition("test.private_services_locator")?;
        let definitions = container.get_definitions().clone();
        let mut private_services = match private_container.argument(0)? {
            Value::Array(a) => a,
            other => {
                return Err(php_error(format!(
                    "foreach() argument must be of type array|object, {} given",
                    other.value_name()
                )));
            }
        };
        let mut renamed_ids = PhpArray::new();

        for (id, argument) in private_services.clone().iter() {
            let (closure, target) = closure_target(argument)?;
            if let Some(target_definition) = definitions.get(&target) {
                closure.set_values(PhpArray::list([Value::from(Reference::new(
                    target.as_str(),
                ))]))?;
                // `$id !== $target`: an integer key never equals the string.
                let same = matches!(id, Key::Str(s) if s.as_bytes() == target.as_bytes());
                if !same {
                    renamed_ids.insert(id.clone(), Value::from(target.as_str()));
                }
                if let Some(inner) = decorator_inner(&target_definition.tag("container.decorator"))
                {
                    renamed_ids.insert(id.clone(), inner);
                }
            } else {
                private_services.remove(id);
            }
        }

        for (id, alias) in container.get_aliases().clone().iter() {
            let mut target = alias.id();
            while container.has_alias(&target) {
                target = container.get_alias(&target)?.id();
            }

            if definition(&definitions, &target, "hasTag")?.has_tag("container.private") {
                private_services.insert(
                    Key::from(id),
                    ServiceClosureArgument::new(Value::from(Reference::new(target.as_str())))
                        .to_value(),
                );
            }

            renamed_ids.insert(Key::from(id), Value::from(target.as_str()));
        }

        private_container.replace_argument(0, Value::Array(private_services.clone()))?;

        let mut private_service_ids = PhpArray::new();
        for (id, argument) in private_services.iter() {
            let (_, target) = closure_target(argument)?;
            if definition(&definitions, &target, "isShared")?.is_shared() {
                private_service_ids.insert(id.clone(), Value::from(target.as_str()));
            }
        }

        let mut non_shared_services = PhpArray::new();
        for (id, definition) in definitions.iter() {
            if (is_visible_id(id)
                || private_services
                    .get(&Key::from(id))
                    .is_some_and(|v| !v.is_null()))
                && !definition.is_shared()
                && !definition.has_errors()
                && !definition.is_abstract()
            {
                non_shared_services.insert(Key::from(id), Value::Bool(true));
            }
        }

        if container.has_definition("test.service_container")
            && (!renamed_ids.is_empty()
                || !non_shared_services.is_empty()
                || !private_service_ids.is_empty())
        {
            container
                .get_definition("test.service_container")?
                .set_argument(2, Value::Array(renamed_ids))
                .set_argument(3, Value::Array(non_shared_services))
                .set_argument(6, Value::Array(private_service_ids));
        }
        Ok(())
    }
}
