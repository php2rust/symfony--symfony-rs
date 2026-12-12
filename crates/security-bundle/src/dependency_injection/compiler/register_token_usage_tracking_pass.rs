//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\RegisterTokenUsageTrackingPass.php:
//! turns on the session usage tracking of the token storage, or uses
//! the untracked storage when there are no sessions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/RegisterTokenUsageTrackingPass.php

use php_value::{Key, PhpString, Value};
use symfony_dependency_injection::argument::BoundArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use super::pass;
use crate::dependency_injection::security_extension::{ref_value, string};

/// `ProcessorInterface::class` (Monolog).
const PROCESSOR_INTERFACE: &str = "Monolog\\Processor\\ProcessorInterface";
/// `TokenStorageInterface::class`.
const TOKEN_STORAGE_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface";

pass!(
    /// `class RegisterTokenUsageTrackingPass implements CompilerPassInterface`.
    RegisterTokenUsageTrackingPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RegisterTokenUsageTrackingPass"
);

impl CompilerPassInterface for RegisterTokenUsageTrackingPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("security.untracked_token_storage") {
            return Ok(());
        }

        let processor_autoconfiguration =
            container.register_for_autoconfiguration(PROCESSOR_INTERFACE);
        let mut bindings = processor_autoconfiguration.bindings();
        // `$bindings + [...]`: an existing key wins.
        let key = Key::from(PhpString::from(TOKEN_STORAGE_INTERFACE));
        if !bindings.contains_key(&key) {
            bindings.insert(
                key,
                Value::from(BoundArgument::new(
                    ref_value("security.untracked_token_storage"),
                    false,
                    0,
                    None,
                )),
            );
        }
        processor_autoconfiguration.set_bindings(&bindings);

        if !container.has("session.factory") {
            container
                .set_alias("security.token_storage", "security.untracked_token_storage")?
                .set_public(true);
            container
                .get_definition("security.untracked_token_storage")?
                .add_tag("kernel.reset", php_value::php_array!["method" => "reset"]);
        } else if container.has_definition("security.context_listener") {
            let class = container.find_definition("security.token_storage")?.class();
            let class = class.map_or(Value::Null, |c| Value::from(c.as_str()));
            let token_storage_class =
                string(&container.get_parameter_bag().resolve_value(&class, &[])?);

            let registry = container.class_registry();
            let has_method = registry
                .class(&token_storage_class)
                .is_some_and(|metadata| {
                    registry
                        .find_method(&metadata, "enableUsageTracking")
                        .is_some()
                });
            if has_method {
                container
                    .get_definition("security.context_listener")?
                    .set_argument(
                        6,
                        Value::Array(php_value::php_array![
                            ref_value("security.token_storage"),
                            "enableUsageTracking"
                        ]),
                    );
            }
        }
        Ok(())
    }
}
