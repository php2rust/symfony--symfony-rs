//! Port of Symfony\Component\HttpKernel\DependencyInjection\ControllerAttributesListenerPass.php:
//! collects the attribute listeners (`addListener()` calls on the event
//! dispatcher for `<kernel event>.<attribute class>`) for
//! `ControllerAttributesListener`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/ControllerAttributesListenerPass.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::http_kernel::KernelEvents;

/// `self::ATTRIBUTE_EVENTS`.
const ATTRIBUTE_EVENTS: [&str; 6] = [
    KernelEvents::CONTROLLER,
    KernelEvents::CONTROLLER_ARGUMENTS,
    KernelEvents::VIEW,
    KernelEvents::RESPONSE,
    KernelEvents::EXCEPTION,
    KernelEvents::FINISH_REQUEST,
];

/// `class ControllerAttributesListenerPass implements CompilerPassInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ControllerAttributesListenerPass;

impl ControllerAttributesListenerPass {
    /// `ControllerAttributesListenerPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\DependencyInjection\\ControllerAttributesListenerPass";

    /// `new ControllerAttributesListenerPass()`.
    pub const fn new() -> Self {
        Self
    }
}

impl CompilerPassInterface for ControllerAttributesListenerPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        if !container.has("event_dispatcher")
            || !container.has_definition("kernel.controller_attributes_listener")
        {
            return Ok(());
        }

        let dispatcher_definition = container.find_definition("event_dispatcher")?;
        let mut attributes_with_listeners = PhpArray::new();

        for call in dispatcher_definition.method_calls().values() {
            let Some(call) = call.as_array() else {
                continue;
            };
            let method = call.get(&Key::Int(0));
            let event_name = call
                .get(&Key::Int(1))
                .and_then(Value::as_array)
                .and_then(|arguments| arguments.get(&Key::Int(0)));
            let (Some(Value::String(method)), Some(Value::String(event_name))) =
                (method, event_name)
            else {
                continue;
            };
            if method.as_bytes() != b"addListener" {
                continue;
            }
            let event_name = event_name.as_bytes();

            for kernel_event in ATTRIBUTE_EVENTS {
                let n = kernel_event.len();
                if event_name.get(n) == Some(&b'.')
                    && event_name.starts_with(kernel_event.as_bytes())
                {
                    let mut listeners = attributes_with_listeners
                        .get(&Key::from(kernel_event))
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    listeners.insert(Key::from_bytes(&event_name[n + 1..]), Value::Bool(true));
                    attributes_with_listeners.insert(kernel_event, Value::Array(listeners));
                    break;
                }
            }
        }

        container
            .get_definition("kernel.controller_attributes_listener")?
            .replace_argument(0, Value::Array(attributes_with_listeners))?;
        Ok(())
    }
}
