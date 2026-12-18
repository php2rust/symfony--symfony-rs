//! The stamps of `Symfony\Component\Messenger\Stamp`: data an
//! [`Envelope`](crate::Envelope) carries beside its message.
//!
//! A stamp is a PHP object ([`PhpObject`]): its class files it in the
//! envelope, and its properties are what `serialize()` writes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Stamp/StampInterface.php Stamp/NonSendableStampInterface.php

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, Value};

use crate::transport::serialization::classes::StampBuild;

mod ack_stamp;
#[cfg(feature = "lock")]
mod deduplicate_stamp;
mod delay_stamp;
mod error_details_stamp;
mod handled_stamp;
mod no_auto_ack_stamp;
mod redelivery_stamp;
pub(crate) mod simple;

pub use ack_stamp::AckStamp;
#[cfg(feature = "lock")]
pub use deduplicate_stamp::{DeduplicateStamp, KeyArg};
pub use delay_stamp::DelayStamp;
pub use error_details_stamp::{ErrorDetailsStamp, FlattenExceptionObject};
pub use handled_stamp::HandledStamp;
pub use no_auto_ack_stamp::NoAutoAckStamp;
pub use redelivery_stamp::RedeliveryStamp;
pub use simple::{
    BusNameStamp, ConsumedByWorkerStamp, DispatchAfterCurrentBusStamp, FlushBatchHandlersStamp,
    HandlerArgumentsStamp, MessageDecodingFailedStamp, ReceivedStamp, RouterContextStamp,
    SentForRetryStamp, SentStamp, SentToFailureTransportStamp, SerializedMessageStamp,
    SerializerStamp, TransportMessageIdStamp, TransportNamesStamp, ValidationStamp,
};

/// `StampInterface`.
pub const STAMP_INTERFACE: &str = "Symfony\\Component\\Messenger\\Stamp\\StampInterface";

/// `NonSendableStampInterface`: a stamp that senders drop.
pub const NON_SENDABLE_STAMP_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Stamp\\NonSendableStampInterface";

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

/// `instanceof` for a stamp class with the given interfaces.
pub(crate) fn stamp_instance_of(class: &str, non_sendable: bool) -> bool {
    class == STAMP_INTERFACE || (non_sendable && class == NON_SENDABLE_STAMP_INTERFACE)
}
