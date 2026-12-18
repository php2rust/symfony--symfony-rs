//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\ReplaceDecoratedRememberMeHandlerPass.php:
//! replaces each firewall's decorated remember-me handler with a copy of
//! the custom handler it decorates.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/ReplaceDecoratedRememberMeHandlerPass.php

use php_value::{Key, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use super::pass;
use crate::dependency_injection::security_extension::string;
use crate::remember_me::DecoratedRememberMeHandler;

/// `HANDLER_TAG`.
const HANDLER_TAG: &str = "security.remember_me_handler";
/// `DecoratedRememberMeHandler::class`.
const DECORATED_REMEMBER_ME_HANDLER: &str = DecoratedRememberMeHandler::CLASS;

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
