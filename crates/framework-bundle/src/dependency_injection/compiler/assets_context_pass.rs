//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\AssetsContextPass.php:
//! the assets context's base path and secure flag, from the parameters or
//! from the router's request context.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/AssetsContextPass.php

use php_value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

/// `AssetsContextPass`.
#[derive(Debug, Clone, Default)]
pub struct AssetsContextPass;

impl AssetsContextPass {
    /// `AssetsContextPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\AssetsContextPass";

    /// `new AssetsContextPass()`.
    pub fn new() -> Self {
        Self
    }
}

/// `(new Definition($class))->setFactory([new
/// Reference('router.request_context'), $method])`.
fn from_request_context(class: &str, method: &str) -> Value {
    let definition = Definition::new(Some(class), PhpArray::new());
    definition.set_factory(Value::Array(PhpArray::list([
        Value::from(Reference::new("router.request_context")),
        Value::from(method),
    ])));
    definition.to_value()
}

impl CompilerPassInterface for AssetsContextPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_definition("assets.context") {
            return Ok(());
        }

        if !container.has_definition("router.request_context") {
            let base_path = container.get_parameter("asset.request_context.base_path")?;
            container.set_parameter(
                "asset.request_context.base_path",
                if base_path.is_null() {
                    Value::from("")
                } else {
                    base_path
                },
            )?;
            let secure = container.get_parameter("asset.request_context.secure")?;
            container.set_parameter(
                "asset.request_context.secure",
                if secure.is_null() {
                    Value::Bool(false)
                } else {
                    secure
                },
            )?;
            return Ok(());
        }

        let context = container.get_definition("assets.context")?;

        if container
            .get_parameter("asset.request_context.base_path")?
            .is_null()
        {
            context.replace_argument(1, from_request_context("string", "getBaseUrl"))?;
        }

        if container
            .get_parameter("asset.request_context.secure")?
            .is_null()
        {
            context.replace_argument(2, from_request_context("bool", "isSecure"))?;
        }

        Ok(())
    }
}
