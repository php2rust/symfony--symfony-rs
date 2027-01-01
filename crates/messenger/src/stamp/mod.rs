//! The stamps of `Symfony\Component\Messenger\Stamp`: data an
//! [`Envelope`](crate::Envelope) carries beside its message.
//!
//! A stamp is a PHP object ([`PhpObject`]): its class files it in the
//! envelope, and its properties are what `serialize()` writes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/StampInterface.php Stamp/NonSendableStampInterface.php Stamp/PropagatedStampInterface.php Stamp/SenderStampInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};

use crate::transport::serialization::classes::StampBuild;

mod ack_stamp;
mod batch_stamp;
#[cfg(feature = "lock")]
mod deduplicate_stamp;
mod delay_stamp;
mod error_details_stamp;
mod handled_stamp;
mod message_stamps;
mod no_auto_ack_stamp;
mod redelivery_stamp;
pub(crate) mod simple;
mod trust_stamp;

pub use ack_stamp::{AckStamp, DeferFlushFn};
pub use batch_stamp::BatchStamp;
#[cfg(feature = "lock")]
pub use deduplicate_stamp::{DeduplicateStamp, KeyArg};
pub use delay_stamp::DelayStamp;
pub use error_details_stamp::{ErrorDetailsStamp, FlattenExceptionObject};
pub use handled_stamp::HandledStamp;
pub use message_stamps::{ChainStamp, DispatchOnFailureStamp, FailedMessageStamp};
pub use no_auto_ack_stamp::NoAutoAckStamp;
pub use redelivery_stamp::RedeliveryStamp;
pub use simple::{
    BusNameStamp, CausationStamp, ConsumedByWorkerStamp, CorrelationStamp,
    DispatchAfterCurrentBusStamp, FlushBatchHandlersStamp, HandlerArgumentsStamp,
    MessageDecodingFailedStamp, MessageIdStamp, OutboxStamp, ReceivedStamp, RedispatchStamp,
    RouterContextStamp, SentForRetryStamp, SentStamp, SentToFailureTransportStamp,
    SerializedMessageStamp, SerializerStamp, TransportMessageIdStamp, TransportNamesStamp,
    ValidationStamp,
};
pub use trust_stamp::{TrustStamp, UnverifiedDecodingFailureStamp};

/// `StampInterface`.
pub const STAMP_INTERFACE: &str = "Symfony\\Component\\Messenger\\Stamp\\StampInterface";

/// `NonSendableStampInterface`: a stamp that senders drop.
pub const NON_SENDABLE_STAMP_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Stamp\\NonSendableStampInterface";

/// `PropagatedStampInterface`: a stamp that is copied onto every message
/// dispatched while the message that carries it is handled.
pub const PROPAGATED_STAMP_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Stamp\\PropagatedStampInterface";

/// `SenderStampInterface`: a non-sendable stamp that tells a sender how to
/// send the message. An outbox stores it with the message.
pub const SENDER_STAMP_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Stamp\\SenderStampInterface";

/// A stamp: any PHP object of a class that implements `StampInterface`.
pub trait StampInterface: PhpObject {
    /// `$stamp->getAmqpEnvelope()->isRedelivery()` for symfony/amqp-messenger's
    /// `AmqpReceivedStamp` (which this crate cannot name); `false` for
    /// every other stamp.
    fn is_amqp_redelivery(&self) -> bool {
        false
    }
}

/// A shared stamp.
pub type Stamp = Arc<dyn StampInterface>;

/// `$stamp instanceof T`, as a `T`.
pub fn stamp_as<T: StampInterface>(stamp: &Stamp) -> Option<&T> {
    (&**stamp as &dyn PhpObject).downcast_ref::<T>()
}

/// A stamp as an [`Arc`].
pub fn stamp(stamp: impl StampInterface) -> Stamp {
    Arc::new(stamp)
}

/// Messenger's stamps that `unserialize()` rebuilds (all but the
/// non-sendable `AckStamp` and `NoAutoAckStamp`, which hold closures).
#[expect(clippy::too_many_lines, reason = "a list of the stamps")]
pub(crate) fn register_builtin_stamps(register: &mut dyn FnMut(&str, StampBuild)) {
    register(
        BusNameStamp::CLASS,
        StampBuild::of(BusNameStamp::from_properties),
    );
    register(
        ConsumedByWorkerStamp::CLASS,
        StampBuild::of(ConsumedByWorkerStamp::from_properties),
    );
    register(
        DispatchAfterCurrentBusStamp::CLASS,
        StampBuild::of(DispatchAfterCurrentBusStamp::from_properties),
    );
    register(
        FlushBatchHandlersStamp::CLASS,
        StampBuild::of(FlushBatchHandlersStamp::from_properties),
    );
    register(
        HandlerArgumentsStamp::CLASS,
        StampBuild::of(HandlerArgumentsStamp::from_properties),
    );
    register(
        MessageDecodingFailedStamp::CLASS,
        StampBuild::of(MessageDecodingFailedStamp::from_properties),
    );
    register(
        ReceivedStamp::CLASS,
        StampBuild::of(ReceivedStamp::from_properties),
    );
    register(
        RouterContextStamp::CLASS,
        StampBuild::of(RouterContextStamp::from_properties),
    );
    register(
        SentForRetryStamp::CLASS,
        StampBuild::of(SentForRetryStamp::from_properties),
    );
    register(
        CausationStamp::CLASS,
        StampBuild::of(CausationStamp::from_properties),
    );
    register(
        ChainStamp::CLASS,
        StampBuild::of(ChainStamp::from_properties),
    );
    register(
        CorrelationStamp::CLASS,
        StampBuild::of(CorrelationStamp::from_properties),
    );
    register(
        DispatchOnFailureStamp::CLASS,
        StampBuild::of(DispatchOnFailureStamp::from_properties),
    );
    register(
        FailedMessageStamp::CLASS,
        StampBuild::of(FailedMessageStamp::from_properties),
    );
    register(
        MessageIdStamp::CLASS,
        StampBuild::of(MessageIdStamp::from_properties),
    );
    register(
        OutboxStamp::CLASS,
        StampBuild::of(OutboxStamp::from_properties),
    );
    register(
        RedispatchStamp::CLASS,
        StampBuild::of(RedispatchStamp::from_properties),
    );
    register(
        TrustStamp::CLASS,
        StampBuild::of(TrustStamp::from_properties),
    );
    register(
        UnverifiedDecodingFailureStamp::CLASS,
        StampBuild::of(UnverifiedDecodingFailureStamp::from_properties),
    );
    register(SentStamp::CLASS, StampBuild::of(SentStamp::from_properties));
    register(
        SentToFailureTransportStamp::CLASS,
        StampBuild::of(SentToFailureTransportStamp::from_properties),
    );
    register(
        SerializedMessageStamp::CLASS,
        StampBuild::of(SerializedMessageStamp::from_properties),
    );
    register(
        SerializerStamp::CLASS,
        StampBuild::of(SerializerStamp::from_properties),
    );
    register(
        TransportMessageIdStamp::CLASS,
        StampBuild::of(TransportMessageIdStamp::from_properties),
    );
    register(
        TransportNamesStamp::CLASS,
        StampBuild::of(TransportNamesStamp::from_properties),
    );
    register(
        ValidationStamp::CLASS,
        StampBuild::of(ValidationStamp::from_properties),
    );
    register(
        DelayStamp::CLASS,
        StampBuild::of(DelayStamp::from_properties),
    );
    register(
        ErrorDetailsStamp::CLASS,
        StampBuild::of(ErrorDetailsStamp::from_properties),
    );
    register(
        HandledStamp::CLASS,
        StampBuild::of(HandledStamp::from_properties),
    );
    register(
        RedeliveryStamp::CLASS,
        StampBuild::of(RedeliveryStamp::from_properties),
    );
    #[cfg(feature = "lock")]
    register(
        DeduplicateStamp::CLASS,
        StampBuild::of(DeduplicateStamp::from_properties),
    );
}

/// The private properties of an object of `class`, as `serialize()` names
/// them.
pub(crate) fn private_properties(class: &str, properties: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in properties {
        array.insert(format!("\0{class}\0{name}"), value);
    }
    array
}

/// The getters of a stamp with these private properties: `getDelay` for
/// `delay`. `force()` and `onlyDeduplicateInQueue()` have the name of their
/// property.
fn getters(properties: &PhpArray) -> impl Iterator<Item = (String, &Value)> {
    properties.iter().filter_map(|(key, value)| {
        let Key::Str(key) = key else {
            return None;
        };
        let key = key.to_string_lossy();
        let (_, name) = key.strip_prefix('\0')?.split_once('\0')?;
        if matches!(name, "force" | "onlyDeduplicateInQueue") {
            return Some((name.to_owned(), value));
        }
        let (first, rest) = name.split_at_checked(1)?;
        Some((format!("get{}{rest}", first.to_ascii_uppercase()), value))
    })
}

/// The names of the getters of a stamp.
pub(crate) fn getter_names(stamp: &dyn PhpObject) -> Vec<String> {
    getters(&stamp.properties()).map(|(name, _)| name).collect()
}

/// `$stamp->$name()` of a getter; `None` for another method.
pub(crate) fn call_getter(stamp: &dyn PhpObject, name: &str) -> Option<Result<Value, Thrown>> {
    getters(&stamp.properties())
        .find(|(getter, _)| getter.eq_ignore_ascii_case(name))
        .map(|(_, value)| Ok(value.clone()))
}

/// `instanceof` for a stamp class with the given interfaces.
pub(crate) fn stamp_instance_of(class: &str, non_sendable: bool) -> bool {
    class == STAMP_INTERFACE || (non_sendable && class == NON_SENDABLE_STAMP_INTERFACE)
}
