//! Port of Symfony\Component\Messenger\Transport\Serialization\StampHeaderMapperInterface.php
//! and IdentityStampHeaderMapper.php: stamps as plain headers and back, so
//! that `InteropSerializer` can send stamps to another application.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Serialization/StampHeaderMapperInterface.php Transport/Serialization/IdentityStampHeaderMapper.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::Envelope;
use crate::stamp::{CausationStamp, CorrelationStamp, MessageIdStamp, Stamp, stamp};

/// `StampHeaderMapperInterface`.
///
/// A mapper gives no stamp for a header value that it cannot read. Stamps
/// that implement `NonSendableStampInterface` are neither given to
/// `to_headers()` nor accepted from `to_stamps()`.
pub trait StampHeaderMapperInterface: Send + Sync {
    /// `toHeaders($envelope)`: the headers to send for the stamps of the
    /// envelope.
    fn to_headers(&self, envelope: &Envelope) -> PhpArray;

    /// `toStamps($headers)`: the stamps to add to a received envelope,
    /// from its headers as received, whose values can be of any type.
    fn to_stamps(&self, headers: &PhpArray) -> Vec<Stamp>;
}

/// `IdentityStampHeaderMapper` (final): the `MessageIdStamp`,
/// `CorrelationStamp` and `CausationStamp` of a message as the
/// `message_id`, `correlation_id` and `causation_id` headers.
#[derive(Debug, Clone, Copy, Default)]
pub struct IdentityStampHeaderMapper;

impl IdentityStampHeaderMapper {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\Serialization\\IdentityStampHeaderMapper";
}

/// A header, the id of its stamp in an envelope, and the stamp of an id.
type Header = (
    &'static str,
    fn(&Envelope) -> Option<String>,
    fn(String) -> Stamp,
);

const HEADERS: [Header; 3] = [
    (
        "message_id",
        |envelope| {
            envelope
                .last_of::<MessageIdStamp>(MessageIdStamp::CLASS)
                .map(|stamp| stamp.get_id().clone())
        },
        |id| stamp(MessageIdStamp::new(id)),
    ),
    (
        "correlation_id",
        |envelope| {
            envelope
                .last_of::<CorrelationStamp>(CorrelationStamp::CLASS)
                .map(|stamp| stamp.get_id().clone())
        },
        |id| stamp(CorrelationStamp::new(id)),
    ),
    (
        "causation_id",
        |envelope| {
            envelope
                .last_of::<CausationStamp>(CausationStamp::CLASS)
                .map(|stamp| stamp.get_id().clone())
        },
        |id| stamp(CausationStamp::new(id)),
    ),
];

impl StampHeaderMapperInterface for IdentityStampHeaderMapper {
    fn to_headers(&self, envelope: &Envelope) -> PhpArray {
        let mut headers = PhpArray::new();
        for (name, id_of, _) in HEADERS {
            if let Some(id) = id_of(envelope) {
                headers.insert(name, Value::from(id));
            }
        }
        headers
    }

    fn to_stamps(&self, headers: &PhpArray) -> Vec<Stamp> {
        HEADERS
            .into_iter()
            .filter_map(|(name, _, stamp_of)| {
                let id = match headers.get(&name.into())? {
                    // AMQP header tables can hold integers
                    Value::Int(id) => id.to_string(),
                    Value::String(id) => id.to_string_lossy().into_owned(),
                    _ => return None,
                };
                (!id.is_empty()).then(|| stamp_of(id))
            })
            .collect()
    }
}
