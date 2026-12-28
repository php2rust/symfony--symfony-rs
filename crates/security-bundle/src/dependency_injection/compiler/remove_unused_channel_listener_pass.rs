//! Port of RemoveUnusedChannelListenerPass.php: removes the
//! channel listener from the firewalls when no access control rule requires
//! a channel.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/RemoveUnusedChannelListenerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::argument::IteratorArgument;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Reference, Result};

use super::{pass, string_list};
use crate::dependency_injection::security_extension::string;

/// `AccessMap::class`.
const ACCESS_MAP: &str = "Symfony\\Component\\Security\\Http\\AccessMap";

pass!(
    /// `final class RemoveUnusedChannelListenerPass implements CompilerPassInterface`.
    RemoveUnusedChannelListenerPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RemoveUnusedChannelListenerPass"
);

impl CompilerPassInterface for RemoveUnusedChannelListenerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has_parameter("security.firewalls") || !container.has("security.access_map") {
            return Ok(());
        }

        let access_map = container.find_definition("security.access_map")?;
        if access_map.class().as_deref() != Some(ACCESS_MAP)
            || access_map.factory().is_truthy()
            || access_map.configurator().is_truthy()
        {
            return Ok(());
        }

        for method_call in access_map.method_calls().values() {
            let Some(method_call) = method_call.as_array() else {
                continue;
            };
            let method = method_call.get(&Key::Int(0)).map(string);
            let channel = method_call
                .get(&Key::Int(1))
                .and_then(Value::as_array)
                .and_then(|arguments| {
                    let set = |key: &Key| arguments.get(key).filter(|v| !v.is_null()).cloned();
                    set(&Key::Int(2)).or_else(|| set(&Key::from("$channel")))
                });
            if method.as_deref() != Some("add") || channel.is_some() {
                return Ok(());
            }
        }

        for firewall_name in string_list(container, "security.firewalls")? {
            let context_id = format!("security.firewall.map.context.{firewall_name}");
            if !container.has_definition(&context_id) {
                continue;
            }

            let listeners = container.get_definition(&context_id)?.argument(0)?;
            if let Some(listeners) = IteratorArgument::from_value(&listeners) {
                let kept: Vec<Value> = listeners
                    .values()
                    .values()
                    .filter(|listener| {
                        let id = Reference::from_value(listener)
                            .map_or_else(|| string(listener), |r| r.id().to_owned());
                        id != "security.channel_listener"
                    })
                    .cloned()
                    .collect();
                listeners.set_values(PhpArray::list(kept));
            }
        }
        Ok(())
    }
}
