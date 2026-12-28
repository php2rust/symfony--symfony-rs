//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\ReplaceDecoratedRememberMeHandlerPass.php:
//! replaces each firewall's decorated remember-me handler with a copy of
//! the custom handler it decorates.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/ReplaceDecoratedRememberMeHandlerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, Reference, Result};

use super::pass;
use crate::dependency_injection::security_extension::string;
use crate::remember_me::DecoratedRememberMeHandler;

/// `HANDLER_TAG`.
const HANDLER_TAG: &str = "security.remember_me_handler";
/// `DecoratedRememberMeHandler::class`.
const DECORATED_REMEMBER_ME_HANDLER: &str = DecoratedRememberMeHandler::CLASS;
/// `AbstractRememberMeHandler::class`.
const ABSTRACT_REMEMBER_ME_HANDLER: &str =
    "Symfony\\Component\\Security\\Http\\RememberMe\\AbstractRememberMeHandler";

pass!(
    /// `final class ReplaceDecoratedRememberMeHandlerPass implements CompilerPassInterface`.
    ReplaceDecoratedRememberMeHandlerPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\ReplaceDecoratedRememberMeHandlerPass"
);

impl CompilerPassInterface for ReplaceDecoratedRememberMeHandlerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let mut handled_firewalls: Vec<Value> = Vec::new();
        let tagged = container.find_tagged_service_ids(HANDLER_TAG, false)?;
        for (definition_id, remember_me_handler_tags) in tagged.iter() {
            let definition = container.find_definition(definition_id)?;
            if definition.class().as_deref() != Some(DECORATED_REMEMBER_ME_HANDLER) {
                continue;
            }

            // get the actual custom remember me handler definition (passed to the decorator)
            let inner = definition.argument(0)?;
            let inner_id =
                Reference::from_value(&inner).map_or_else(|| string(&inner), |r| r.id().to_owned());
            let real_remember_me_handler = container.find_definition(&inner_id)?;

            let firewall_options = definition
                .arguments()
                .get(&Key::from(1))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();

            for tag in remember_me_handler_tags.values() {
                let Some(tag) = tag.as_array() else {
                    continue;
                };
                let firewall = tag.get(&Key::from("firewall")).cloned().unwrap_or_default();
                // some custom handlers may be used on multiple firewalls in the same application
                if handled_firewalls.iter().any(|f| f.identical(&firewall)) {
                    continue;
                }

                let remember_me_handler = real_remember_me_handler.clone_object();
                remember_me_handler.add_tag(HANDLER_TAG, tag.clone());
                add_firewall_options(container, &remember_me_handler, &firewall_options)?;
                container.set_definition(
                    &format!(
                        "security.authenticator.remember_me_handler.{}",
                        string(&firewall)
                    ),
                    remember_me_handler,
                )?;

                handled_firewalls.push(firewall);
            }
        }
        Ok(())
    }
}

/// `addFirewallOptions($container, $definition, $firewallOptions)`: passes
/// the options of the firewall to handlers that extend
/// `AbstractRememberMeHandler`. The options set on the service definition,
/// or as the default value of the parameter, win.
fn add_firewall_options(
    container: &mut ContainerBuilder,
    definition: &Definition,
    firewall_options: &PhpArray,
) -> Result<()> {
    if firewall_options.is_empty() || definition.factory().is_truthy() {
        return Ok(());
    }
    let class = definition.class();
    let Some(class) = container.get_reflection_class(class.as_deref(), false)? else {
        return Ok(());
    };
    let registry = container.class_registry();
    if class.name == ABSTRACT_REMEMBER_ME_HANDLER
        || !registry.is_a(&class.name, ABSTRACT_REMEMBER_ME_HANDLER)
    {
        return Ok(());
    }
    let Some((_, constructor)) = registry.find_method(&class, "__construct") else {
        return Ok(());
    };
    let Some((i, parameter)) = (0_i64..)
        .zip(&constructor.parameters)
        .find(|(_, parameter)| parameter.name == "options")
    else {
        return Ok(());
    };

    let arguments = definition.arguments();
    let key = if arguments.contains_key(&Key::from("$options")) {
        Key::from("$options")
    } else if arguments.contains_key(&Key::from(i)) {
        Key::from(i)
    } else if arguments.keys().any(|key| matches!(key, Key::Str(_))) {
        // autowiring switches to named arguments when it skips a default value
        Key::from("options")
    } else if i64::try_from(arguments.len()) == Ok(i) {
        Key::from(i)
    } else {
        return Ok(());
    };

    let options = match arguments.get(&key) {
        None | Some(Value::Null) => parameter
            .default
            .clone()
            .unwrap_or_else(|| Value::Array(PhpArray::new())),
        Some(options) => options.clone(),
    };
    if let Value::Array(mut options) = options {
        options.union(firewall_options);
        definition.set_argument(&key, Value::Array(options));
    }
    Ok(())
}
