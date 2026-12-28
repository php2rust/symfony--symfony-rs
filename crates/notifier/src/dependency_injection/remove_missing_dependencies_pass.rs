//! Port of Symfony\Component\Notifier\DependencyInjection\RemoveMissingDependenciesPass.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier DependencyInjection/RemoveMissingDependenciesPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::bundle_support::tree;
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};

const FAILED_MESSAGES: &str = ".notifier.notification_on_failed_messages";
const LISTENER: &str = "notifier.notification_logger_listener";
const EMAIL_CHANNEL: &str = "notifier.channel.email";

/// Wires the services to the ones that other bundles register, and drops
/// those that miss a dependency (`class RemoveMissingDependenciesPass`).
#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveMissingDependenciesPass;

impl RemoveMissingDependenciesPass {
    /// `RemoveMissingDependenciesPass::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\DependencyInjection\\RemoveMissingDependenciesPass";

    /// `new RemoveMissingDependenciesPass()`.
    pub const fn new() -> Self {
        Self
    }
}

/// The only address of the last `From` header with one, in the method calls
/// of the headers of the mailer's message listener.
fn from_header(calls: &PhpArray) -> Option<Value> {
    let mut sender = None;
    for call in calls.values() {
        let argument =
            |i| tree::get_index(call, 1).and_then(|arguments| tree::get_index(arguments, i));
        let is_from = argument(0)
            .and_then(Value::to_php_string)
            .is_some_and(|name| name.as_bytes().eq_ignore_ascii_case(b"from"));
        if tree::get_index(call, 0) != Some(&Value::from("addHeader")) || !is_from {
            continue;
        }
        match argument(1) {
            Some(Value::Array(from)) if from.len() == 1 => sender = from.values().next().cloned(),
            None | Some(Value::Array(_) | Value::Null) => {}
            from => sender = from.cloned(),
        }
    }
    sender
}

/// The sender of the notification emails: the one of the mailer's envelope,
/// or its `From` header.
fn sender(container: &ContainerBuilder) -> Result<Value> {
    let sender = container
        .get_definition("mailer.envelope_listener")?
        .argument(0)?;
    if !sender.is_null() || !container.has_definition("mailer.message_listener") {
        return Ok(sender);
    }
    let headers = container
        .get_definition("mailer.message_listener")?
        .argument(0)?;
    Ok(Definition::from_value(&headers)
        .and_then(|headers| from_header(&headers.method_calls()))
        .unwrap_or_default())
}

impl CompilerPassInterface for RemoveMissingDependenciesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        let notify_on_failed_messages = container.has_parameter(FAILED_MESSAGES)
            && container.get_parameter(FAILED_MESSAGES)?.is_truthy();
        container.get_parameter_bag_mut().remove(FAILED_MESSAGES)?;

        if !container.has_definition("notifier") {
            return Ok(());
        }

        if container.has_alias("messenger.default_bus") {
            if notify_on_failed_messages {
                container
                    .get_definition("notifier.failed_message_listener")?
                    .add_tag("kernel.event_subscriber", PhpArray::new());
            }

            // as we have a bus, the channels don't need the transports
            for channel in ["chat", "email", "sms", "push", "desktop"] {
                let id = format!("notifier.channel.{channel}");
                if !container.has_definition(&id) {
                    continue;
                }
                let channel = container.get_definition(&id)?;
                if !channel.argument(1)?.is_null() {
                    channel.set_argument(0, Value::Null);
                }
            }
        }

        if container.has_definition(EMAIL_CHANNEL) {
            if container.has_definition("mailer.envelope_listener") {
                let sender = sender(container)?;
                container
                    .get_definition(EMAIL_CHANNEL)?
                    .set_argument(2, sender);
            } else {
                container.remove_definition(EMAIL_CHANNEL);
            }
        }

        if !container.has_definition(LISTENER) || container.has("test.client") {
            // the test assertions read the listener directly, so it must keep collecting unconditionally
            return Ok(());
        }

        // the listener keeps every one of them for the lifetime of the process, so let it skip
        // the notifications nobody will collect
        container.get_definition(LISTENER)?.set_argument(
            0,
            Reference::with_behavior("profiler.is_disabled_state_checker", InvalidBehavior::Null),
        );
        Ok(())
    }
}
