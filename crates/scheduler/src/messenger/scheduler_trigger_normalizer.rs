//! Port of Messenger/Serializer/Normalizer/SchedulerTriggerNormalizer.php:
//! a trigger in a messenger message is written as its description and read
//! back as a trigger that only has the description.
//!
//! Upstream: symfony/scheduler Messenger/Serializer/Normalizer/SchedulerTriggerNormalizer.php

use std::sync::Arc;

use php_date::DateTimeImmutable;
use php_value::Value;
use symfony_messenger::transport::serialization::MESSENGER_SERIALIZATION_CONTEXT;
use symfony_serializer::normalizer::{
    DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::{Context, Result, SerializerComponent};

use crate::exception::{Error, Result as SchedulerResult};
use crate::trigger::{TRIGGER_INTERFACE, TriggerInterface, TriggerObject};

/// `SchedulerTriggerNormalizer` (final).
#[derive(Debug, Default, Clone, Copy)]
pub struct SchedulerTriggerNormalizer;

impl SchedulerTriggerNormalizer {
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Messenger\\Serializer\\Normalizer\\SchedulerTriggerNormalizer";

    /// `new SchedulerTriggerNormalizer()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$context[Serializer::MESSENGER_SERIALIZATION_CONTEXT] ?? false`.
fn messenger_context(context: &Context) -> bool {
    context
        .get(&MESSENGER_SERIALIZATION_CONTEXT.into())
        .is_some_and(Value::is_truthy)
}

/// The anonymous trigger `denormalize()` gives.
#[derive(Debug)]
struct DeserializedTrigger {
    description: String,
}

impl DeserializedTrigger {
    /// The class name PHP gives an anonymous class, without its file part.
    const CLASS: &'static str = "TriggerInterface@anonymous";
}

impl TriggerInterface for DeserializedTrigger {
    fn to_php_string(&self) -> String {
        self.description.clone()
    }

    fn get_next_run_date(
        &self,
        _run: &DateTimeImmutable,
    ) -> SchedulerResult<Option<DateTimeImmutable>> {
        Err(Error::other(
            "LogicException",
            "Not possible to get next run date from a deserialized trigger.",
        ))
    }

    fn class(&self) -> &str {
        Self::CLASS
    }
}

impl SupportedTypesInterface for SchedulerTriggerNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(TRIGGER_INTERFACE.to_owned(), Some(false))]
    }
}

impl NormalizerInterface for SchedulerTriggerNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        // `(string) $data`.
        Ok(TriggerObject::of(data).map_or(Value::Null, |trigger| {
            Value::from(trigger.to_php_string().as_str())
        }))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(TriggerObject::of(data).is_some() && messenger_context(context))
    }
}

impl DenormalizerInterface for SchedulerTriggerNormalizer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<Value> {
        let description = match &data {
            Value::String(text) => text.to_string_lossy().into_owned(),
            other => other
                .to_php_string()
                .map_or_else(String::new, |text| text.to_string_lossy().into_owned()),
        };
        Ok(TriggerObject::value(Arc::new(DeserializedTrigger {
            description,
        })))
    }

    fn supports_denormalization(
        &self,
        data: &Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<bool> {
        Ok(ty == TRIGGER_INTERFACE
            && messenger_context(context)
            && matches!(data, Value::String(_)))
    }
}

impl SerializerComponent for SchedulerTriggerNormalizer {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
