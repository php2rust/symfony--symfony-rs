//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\MakeFirewallsEventDispatcherTraceablePass.php:
//! in debug mode, decorates each firewall's event dispatcher with a
//! `TraceableEventDispatcher`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/MakeFirewallsEventDispatcherTraceablePass.php

use std::collections::HashMap;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, InvalidBehavior, Reference, Result};

use super::{pass, string_list};
use crate::dependency_injection::security_extension::{ref_value, string};

/// `TraceableEventDispatcher::class`.
const TRACEABLE_EVENT_DISPATCHER: &str =
    "Symfony\\Component\\EventDispatcher\\Debug\\TraceableEventDispatcher";

pass!(
    /// `class MakeFirewallsEventDispatcherTraceablePass implements CompilerPassInterface`.
    MakeFirewallsEventDispatcherTraceablePass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\MakeFirewallsEventDispatcherTraceablePass"
);

impl CompilerPassInterface for MakeFirewallsEventDispatcherTraceablePass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("event_dispatcher") || !container.has_parameter("security.firewalls") {
            return Ok(());
        }

        if !container.get_parameter("kernel.debug")?.is_truthy()
            || !container.has("debug.stopwatch")
        {
            return Ok(());
        }

        let mut debug_ids: HashMap<String, String> = HashMap::new();

        for firewall_name in string_list(container, "security.firewalls")? {
            let dispatcher_id = format!("security.event_dispatcher.{firewall_name}");

            if !container.has(&dispatcher_id) {
                continue;
            }

            let debug_id = format!("debug.{dispatcher_id}");
            debug_ids.insert(dispatcher_id.clone(), debug_id.clone());

            let definition = container.register(&debug_id, Some(TRACEABLE_EVENT_DISPATCHER))?;
            definition.set_decorated_service(
                Some(&dispatcher_id),
                None,
                0,
                InvalidBehavior::Exception,
            )?;
            definition
                .set_arguments(PhpArray::list([
                    ref_value(&format!("{debug_id}.inner")),
                    ref_value("debug.stopwatch"),
                    Value::from(Reference::with_behavior("logger", InvalidBehavior::Null)),
                    Value::from(Reference::with_behavior(
                        "request_stack",
                        InvalidBehavior::Null,
                    )),
                ]))
                .add_tag(
                    "monolog.logger",
                    php2rs_compatibility_tools::value::php_array!["channel" => "event"],
                )
                .add_tag(
                    "kernel.reset",
                    php2rs_compatibility_tools::value::php_array!["method" => "reset"],
                );
        }

        for tag_name in ["kernel.event_subscriber", "kernel.event_listener"] {
            let tagged = container.find_tagged_service_ids(tag_name, false)?;
            for (tagged_service_id, tags) in tagged.iter() {
                let tagged_service_definition = container.find_definition(tagged_service_id)?;
                tagged_service_definition.clear_tag(tag_name);

                for tag in tags.values() {
                    let mut tag = tag.as_array().cloned().unwrap_or_default();
                    let dispatcher_key = Key::from("dispatcher");
                    if let Some(dispatcher) = tag.get(&dispatcher_key).cloned()
                        && dispatcher.is_truthy()
                    {
                        let dispatcher = string(&dispatcher);
                        let new_id = debug_ids.get(&dispatcher).cloned().unwrap_or(dispatcher);
                        tag.insert(dispatcher_key, Value::from(new_id.as_str()));
                    }
                    tagged_service_definition.add_tag(tag_name, tag);
                }
            }
        }
        Ok(())
    }
}
