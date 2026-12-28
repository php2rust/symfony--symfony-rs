//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\AmpSqlReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/AmpSqlReceiver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, ListableReceiverInterface,
    MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::SerializerInterface;

use super::amp_sql_received_stamp::AmpSqlReceivedStamp;
use super::connection::{Connection, ReadMessage};

const MESSAGE_DECODING_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// Reads messages from the table.
pub struct AmpSqlReceiver {
    connection: Arc<Connection>,
    serializer: Arc<dyn SerializerInterface>,
}

impl AmpSqlReceiver {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmpSql\\Transport\\AmpSqlReceiver";

    /// `new AmpSqlReceiver($connection, $serializer)`.
    pub fn new(connection: Arc<Connection>, serializer: Arc<dyn SerializerInterface>) -> Self {
        Self {
            connection,
            serializer,
        }
    }

    /// `findReceivedStampId($envelope)`.
    fn find_received_stamp_id(envelope: &Envelope) -> Result<Value> {
        envelope
            .last_of::<AmpSqlReceivedStamp>(AmpSqlReceivedStamp::CLASS)
            .map(|stamp| stamp.get_id().clone())
            .ok_or_else(|| {
                MessengerException::new(
                    ExceptionClass::Logic,
                    "No AmpSqlReceivedStamp found on the Envelope.",
                )
                .into_throwable()
            })
    }

    /// `createEnvelopeFromData($data)`.
    fn create_envelope_from_data(&self, data: ReadMessage) -> Result<Envelope> {
        let stamps: Vec<Stamp> = vec![
            stamp(AmpSqlReceivedStamp::new(data.id.clone())),
            stamp(TransportMessageIdStamp::new(data.id)),
        ];
        let encoded_envelope: PhpArray = [
            (Key::from("body"), Value::String(data.body)),
            (Key::from("headers"), Value::Array(data.headers)),
        ]
        .into_iter()
        .collect();

        match self.serializer.decode(&encoded_envelope) {
            Ok(envelope) => Ok(envelope
                .without_all(TransportMessageIdStamp::CLASS)
                .with(stamps)),
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                // `MessageDecodingFailedException::wrap()`
                let exception = MessengerException::new(
                    ExceptionClass::MessageDecodingFailed(encoded_envelope),
                    e.message(),
                )
                .with_code(php2rs_compatibility_tools::value::ops::to_int(&e.code()))
                .with_previous(e);
                Ok(Envelope::new(Arc::new(exception), stamps))
            }
            Err(e) => Err(e),
        }
    }
}

impl ReceiverInterface for AmpSqlReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.connection
            .get(fetch_size.unwrap_or(1).max(1))?
            .into_iter()
            .map(|data| self.create_envelope_from_data(data))
            .collect()
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .ack(&Self::find_received_stamp_id(envelope)?)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .reject(&Self::find_received_stamp_id(envelope)?)
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }

    fn as_listable_receiver(&self) -> Option<&dyn ListableReceiverInterface> {
        Some(self)
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for AmpSqlReceiver {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.connection
            .keepalive(&Self::find_received_stamp_id(envelope)?, seconds)
    }
}

impl MessageCountAwareInterface for AmpSqlReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.connection.get_message_count()
    }
}

impl ListableReceiverInterface for AmpSqlReceiver {
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        self.all_lazily(limit).collect()
    }

    fn all_lazily(&self, limit: Option<i64>) -> LazyEnvelopes<'_> {
        if limit.is_none() {
            return Box::new(
                self.connection
                    .find_all_in_batches()
                    .map(|data| self.create_envelope_from_data(data?)),
            );
        }

        match self.connection.find_all(limit) {
            Ok(messages) => Box::new(
                messages
                    .into_iter()
                    .map(|data| self.create_envelope_from_data(data)),
            ),
            Err(e) => Box::new(std::iter::once(Err(e))),
        }
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        self.connection
            .find(id)?
            .map(|data| self.create_envelope_from_data(data))
            .transpose()
    }
}
