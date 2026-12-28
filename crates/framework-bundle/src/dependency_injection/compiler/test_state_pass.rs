//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\TestStatePass.php:
//! gives the test container the services tagged `kernel.test_state`.
//!
//! With `method`, the method is called when `KernelTestCase` shuts the
//! kernel down at the end of a test. With `keep`, a copy of the service is
//! kept each time the `services_resetter` service resets it, until the end
//! of the test. The copy is shallow: the `reset()` method of the service
//! must replace its state instead of changing it in place, unless the
//! service has its own `clone`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/TestStatePass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, InvalidBehavior, Reference, Result};

/// `TestStatePass`.
#[derive(Debug, Clone, Default)]
pub struct TestStatePass;

impl TestStatePass {
    /// `TestStatePass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\TestStatePass";

    /// `new TestStatePass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `$first + $rest`: the entry of the test container, then the others.
fn test_container_first(value: Value, rest: &PhpArray) -> PhpArray {
    let mut values = PhpArray::new();
    values.insert("test.service_container", value);
    for (key, value) in rest {
        if !values.contains_key(key) {
            values.insert(key.clone(), value.clone());
        }
    }
    values
}

impl CompilerPassInterface for TestStatePass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("test.service_container") {
            return Ok(());
        }

        let mut kept_services = PhpArray::new();
        let mut methods = PhpArray::new();

        for (id, tags) in container
            .find_tagged_service_ids("kernel.test_state", true)?
            .iter()
        {
            let mut service_methods = Vec::new();
            for attributes in tags.values() {
                let attribute = |name: &str| {
                    attributes
                        .as_array()
                        .and_then(|a| a.get(&Key::from(name)))
                        .filter(|v| !v.is_null())
                };
                let keep = attribute("keep").is_some_and(Value::is_truthy);
                let method = attribute("method");
                if !keep && method.is_none() {
                    return Err(Error::invalid_argument(format!(
                        "Tag \"kernel.test_state\" requires the \"keep\" or the \"method\" attribute to be set on service \"{id}\"."
                    )));
                }

                if keep {
                    kept_services.insert(
                        Key::from(id),
                        Value::from(Reference::with_behavior(
                            id,
                            InvalidBehavior::IgnoreUninitialized,
                        )),
                    );
                }

                service_methods.extend(method.cloned());
            }
            if !service_methods.is_empty() {
                methods.insert(Key::from(id), Value::Array(PhpArray::list(service_methods)));
            }
        }

        let keeps = !kept_services.is_empty();
        container
            .get_definition("test.service_container")?
            .set_argument(4, IteratorArgument::new(kept_services))
            .set_argument(5, Value::Array(methods));

        if !keeps || !container.has("services_resetter") {
            return Ok(());
        }

        let resetter = container.find_definition("services_resetter")?;
        let arguments = resetter.arguments();
        let Some(services) = arguments
            .get(&Key::Int(0))
            .and_then(IteratorArgument::from_value)
        else {
            return Ok(());
        };

        // the copies must be taken before the kept services are reset
        services.set_values(test_container_first(
            Value::from(Reference::new("test.service_container")),
            &services.values(),
        ));
        let reset_methods = resetter.argument(1)?;
        resetter.replace_argument(
            1,
            Value::Array(test_container_first(
                Value::Array(php_array![php_array![
                    "keepStateBeforeReset",
                    false,
                    "flag"
                ]]),
                &reset_methods.as_array().cloned().unwrap_or_default(),
            )),
        )?;
        Ok(())
    }
}
