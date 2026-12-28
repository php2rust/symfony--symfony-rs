//! Port of Tests/Messenger/Serializer/Normalizer/SchedulerTriggerNormalizerTest.php.
//!
//! Upstream: symfony/scheduler Tests/Messenger/Serializer/Normalizer/SchedulerTriggerNormalizerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_scheduler::messenger::SchedulerTriggerNormalizer;
use php2rs_rustfony_scheduler::trigger::{
    CallbackTrigger, PeriodicalTrigger, SerializedTrigger, TRIGGER_INTERFACE, TriggerObject,
};
use rstest::{fixture, rstest};
use symfony_serializer::normalizer::{DenormalizerInterface, NormalizerInterface};

use crate::support::std_class;

#[fixture]
fn normalizer() -> SchedulerTriggerNormalizer {
    SchedulerTriggerNormalizer::new()
}

fn callback_trigger() -> Value {
    TriggerObject::value(Arc::new(CallbackTrigger::new(|_| Ok(None), Some("test1"))))
}

fn periodical_trigger() -> Value {
    TriggerObject::value(Arc::new(PeriodicalTrigger::new(5, None, None).unwrap()))
}

fn messenger_context() -> PhpArray {
    let mut context = PhpArray::new();
    context.insert("messenger_serialization", Value::Bool(true));
    context
}

fn array_a_b() -> Value {
    let mut array = PhpArray::new();
    array.insert("a", Value::from("b"));
    Value::Array(array)
}

#[rstest]
#[case::CallbackTrigger(callback_trigger(), "test1")]
#[case::PeriodicalTrigger(periodical_trigger(), "every 5 seconds")]
fn testNormalize(
    normalizer: SchedulerTriggerNormalizer,
    #[case] data: Value,
    #[case] expected: &str,
) {
    assert_eq!(
        Value::from(expected),
        normalizer.normalize(&data, None, &PhpArray::new()).unwrap()
    );
}

#[rstest]
#[case::CallbackTrigger_messenger_context(callback_trigger(), messenger_context(), true)]
#[case::CallbackTrigger_normal_context(callback_trigger(), PhpArray::new(), false)]
#[case::PeriodicalTrigger_messenger_context(periodical_trigger(), messenger_context(), true)]
#[case::PeriodicalTrigger_normal_context(periodical_trigger(), PhpArray::new(), false)]
#[case::stdClass_messenger_context(Value::Object(std_class()), messenger_context(), false)]
#[case::stdClass_normal_context(Value::Object(std_class()), PhpArray::new(), false)]
fn testSupportsNormalization(
    normalizer: SchedulerTriggerNormalizer,
    #[case] data: Value,
    #[case] context: PhpArray,
    #[case] expected: bool,
) {
    assert_eq!(
        expected,
        normalizer
            .supports_normalization(&data, Some("json"), &context)
            .unwrap()
    );
}

#[rstest]
#[case::unknown_type(Value::from("test"), "stdClass", messenger_context(), false)]
#[case::string_messenger_context(Value::from("test"), TRIGGER_INTERFACE, messenger_context(), true)]
#[case::string_normal_context(Value::from("test"), TRIGGER_INTERFACE, PhpArray::new(), false)]
#[case::array_messenger_context(array_a_b(), TRIGGER_INTERFACE, messenger_context(), false)]
#[case::array_normal_context(array_a_b(), TRIGGER_INTERFACE, PhpArray::new(), false)]
fn testSupportsDenormalization(
    normalizer: SchedulerTriggerNormalizer,
    #[case] data: Value,
    #[case] ty: &str,
    #[case] context: PhpArray,
    #[case] expected: bool,
) {
    assert_eq!(
        expected,
        normalizer
            .supports_denormalization(&data, ty, Some("json"), &context)
            .unwrap()
    );
}

#[rstest]
fn testDenormalize(normalizer: SchedulerTriggerNormalizer) {
    let trigger = normalizer
        .denormalize(
            Value::from("every 5 seconds"),
            TRIGGER_INTERFACE,
            None,
            &PhpArray::new(),
        )
        .unwrap();
    assert!(
        TriggerObject::of(&trigger)
            .unwrap()
            .downcast_ref::<SerializedTrigger>()
            .is_some()
    );
    assert_eq!(
        "every 5 seconds",
        TriggerObject::of(&trigger).unwrap().to_php_string()
    );
}
