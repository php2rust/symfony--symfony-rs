//! Port of Messenger/ScheduledStamp.php: the stamp on each message the
//! scheduler transport gives, with the message's context.
//!
//! PHP's autoloader finds the class when `unserialize()` reads an
//! envelope. Here [`register_classes`] declares it to the messenger
//! serializers; the scheduler's transport, its factory, its event listener
//! and [`ScheduledStamp::new`] call it.
//!
//! Upstream: symfony/scheduler Messenger/ScheduledStamp.php

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_messenger::stamp::StampInterface;
use symfony_messenger::transport::serialization::classes::{
    declared, register_class, register_stamp, type_error,
};

use crate::generator::MessageContext;
use crate::trigger::{
    PeriodicalTrigger, SerializedTrigger, TRIGGER_INTERFACE, Trigger, TriggerObject,
};

/// `ScheduledStamp` (final).
#[derive(Debug, Clone)]
pub struct ScheduledStamp {
    /// `$messageContext` (readonly).
    pub message_context: MessageContext,
}

impl ScheduledStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Messenger\\ScheduledStamp";

    /// `new ScheduledStamp($messageContext)`.
    pub fn new(message_context: MessageContext) -> Self {
        register_classes();
        Self { message_context }
    }

    fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        let value = declared(properties, Self::CLASS)
            .into_iter()
            .find_map(|(name, value)| (name == "messageContext").then_some(value))
            .unwrap_or_default();
        value
            .as_object()
            .and_then(|object| object.downcast_ref::<MessageContext>())
            .map(|context| Self::new(context.clone()))
            .ok_or_else(|| type_error(Self::CLASS, "messageContext", MessageContext::CLASS, &value))
    }
}

/// Declares the stamp, its context and the triggers that can be read back
/// to the messenger serializers.
pub fn register_classes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        register_stamp(ScheduledStamp::CLASS, ScheduledStamp::from_properties);
        register_class(MessageContext::CLASS, |properties| {
            Ok(Arc::new(context_from_properties(properties)?) as Object)
        });
        register_class(SerializedTrigger::CLASS, |properties| {
            trigger_object(
                SerializedTrigger::CLASS,
                SerializedTrigger::from_properties(properties).map(|t| Arc::new(t) as Trigger),
            )
        });
        register_class(PeriodicalTrigger::CLASS, |properties| {
            trigger_object(
                PeriodicalTrigger::CLASS,
                PeriodicalTrigger::from_properties(properties).map(|t| Arc::new(t) as Trigger),
            )
        });
    });
}

fn trigger_object(class: &str, trigger: Option<Trigger>) -> Result<Object, Thrown> {
    trigger
        .map(|trigger| Arc::new(TriggerObject(trigger)) as Object)
        .ok_or_else(|| {
            Thrown::new(
                "Error",
                format!("The properties of the \"{class}\" trigger cannot be read."),
                0,
            )
        })
}

fn context_from_properties(properties: &PhpArray) -> Result<MessageContext, Thrown> {
    let declared = declared(properties, MessageContext::CLASS);
    let get = |name: &str| {
        declared
            .iter()
            .find_map(|(n, value)| (n == name).then(|| value.clone()))
            .unwrap_or_default()
    };
    let refused = |name: &str, ty: &str| type_error(MessageContext::CLASS, name, ty, &get(name));
    let text = |name: &str| match get(name) {
        Value::String(text) => Ok(text.to_string_lossy().into_owned()),
        _ => Err(refused(name, "string")),
    };
    let trigger = TriggerObject::of(&get("trigger"))
        .cloned()
        .ok_or_else(|| refused("trigger", TRIGGER_INTERFACE))?;
    let triggered_at = php2rs_compatibility_tools::date::object::date_of(&get("triggeredAt"))
        .ok_or_else(|| refused("triggeredAt", "DateTimeImmutable"))?;
    let next_trigger_at = match get("nextTriggerAt") {
        Value::Null => None,
        next => Some(
            php2rs_compatibility_tools::date::object::date_of(&next)
                .ok_or_else(|| refused("nextTriggerAt", "?DateTimeImmutable"))?,
        ),
    };
    Ok(MessageContext::new(
        text("name")?,
        text("id")?,
        trigger,
        triggered_at,
        next_trigger_at,
    ))
}

impl PhpObject for ScheduledStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "messageContext",
            Value::new_object(self.message_context.clone()),
        );
        properties
    }

    /// Triggers can hold closures or any other non-serializable state, so
    /// only their description crosses transports.
    fn magic_serialize(&self) -> Option<PhpArray> {
        let mut context = self.message_context.clone();
        context.trigger = Arc::new(SerializedTrigger::new(context.trigger.to_php_string()));
        let mut properties = PhpArray::new();
        properties.insert("messageContext", Value::new_object(context));
        Some(properties)
    }
}

impl StampInterface for ScheduledStamp {}
