//! Port of Symfony\Bundle\FrameworkBundle\DependencyInjection\Compiler\DefaultMessageBusPass.php:
//! wires the services that depend on the default message bus, which only
//! `MessengerBundle` can register.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle DependencyInjection/Compiler/DefaultMessageBusPass.php

use symfony_dependency_injection::bundle_support::Classes;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Result};

use super::default_cache_pools_pass::{lacks_default_lifetime, no_default_lifetime};
use crate::id_of;

const MESSAGE_BUS_INTERFACE: &str = "Symfony\\Component\\Messenger\\MessageBusInterface";

/// `DefaultMessageBusPass`.
#[derive(Debug, Clone, Default)]
pub struct DefaultMessageBusPass;

impl DefaultMessageBusPass {
    /// `DefaultMessageBusPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bundle\\FrameworkBundle\\DependencyInjection\\Compiler\\DefaultMessageBusPass";

    /// `new DefaultMessageBusPass()`.
    pub fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for DefaultMessageBusPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_alias("messenger.default_bus") {
            if container.has_definition("scheduler.event_listener") {
                let classes = Classes(container.class_registry());
                return Err(Error::logic(format!(
                    "Scheduler support cannot be enabled as the Messenger component is not {}",
                    if classes.interface_exists(MESSAGE_BUS_INTERFACE) {
                        "enabled."
                    } else {
                        "installed. Try running \"composer require symfony/messenger\"."
                    }
                )));
            }

            container.remove_definition("cache.messenger.restart_workers_signal");

            return Ok(());
        }

        for (id, definition) in container.get_definitions().iter() {
            let Some(transport) = id.strip_prefix(".messenger.transport.") else {
                continue;
            };
            if !id.ends_with(".claim_check_serializer") {
                continue;
            }

            let pool = id_of(&definition.argument(1)?);

            if !container.has_definition(&pool) {
                continue;
            }
            if lacks_default_lifetime(&container.get_definition(&pool)?.tag("cache.pool")) {
                let transport = transport
                    .strip_suffix(".claim_check_serializer")
                    .unwrap_or_default();

                return Err(no_default_lifetime(&pool, transport));
            }
        }
        Ok(())
    }
}
