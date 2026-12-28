//! The normalizers the Symfony Serializer transport serializer adds.
//!
//! Upstream: none

mod flatten_exception_normalizer;
mod message_stamp_normalizer;

pub use flatten_exception_normalizer::FlattenExceptionNormalizer;
pub use message_stamp_normalizer::MessageStampNormalizer;
use php2rs_compatibility_tools::value::Value;
use symfony_serializer::Context;

/// `$context[Serializer::MESSENGER_SERIALIZATION_CONTEXT] ?? false`.
fn in_messenger_context(context: &Context) -> bool {
    context
        .get(&super::MESSENGER_SERIALIZATION_CONTEXT.into())
        .is_some_and(Value::is_truthy)
}
