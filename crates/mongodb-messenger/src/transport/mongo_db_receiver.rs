//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Transport\MongoDbReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Transport/MongoDbReceiver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, ops};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result};
use symfony_messenger::stamp::{TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, ListableReceiverInterface,
    MessageCountAwareInterface, QueueReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::SerializerInterface;
use symfony_php_mongodb::{Bson, Document, ObjectId};

use super::connection::ConnectionInterface;
use crate::stamp::MongoDbReceivedStamp;

const MESSAGE_DECODING_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// Reads messages from the collection.
pub struct MongoDbReceiver {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

/// The PHP value of a field.
fn to_value(value: &Bson) -> Value {
    match value {
        Bson::Double(v) => Value::Float(*v),
        Bson::String(v) => Value::from(v.as_str()),
        Bson::Document(v) => StdClass::object(to_array(v)),
        Bson::Array(v) => Value::Array(PhpArray::list(v.iter().map(to_value))),
        Bson::Bool(v) => Value::Bool(*v),
        Bson::Int32(v) => Value::Int(i64::from(*v)),
        Bson::Int64(v) => Value::Int(*v),
        // the driver's own classes; the transport writes none here
        Bson::Binary(..)
        | Bson::ObjectId(_)
        | Bson::DateTime(_)
        | Bson::Regex(..)
        | Bson::Timestamp(_)
        | Bson::Null => Value::Null,
    }
}

fn to_array(document: &Document) -> PhpArray {
    document
        .fields()
        .iter()
        .map(|(name, value)| (Key::from(name.as_str()), to_value(value)))
        .collect()
}

impl MongoDbReceiver {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Transport\\MongoDbReceiver";

    /// `new MongoDbReceiver($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Self {
        Self {
            connection,
            serializer,
        }
    }

    /// Fetches one message at a time, so a batch of `fetch_size` messages
    /// is claimed as the worker consumes it, not before.
    fn envelopes(
        &self,
        queue_names: Option<Vec<String>>,
        fetch_size: i64,
    ) -> impl Iterator<Item = Result<Envelope>> + '_ {
        (0..fetch_size.max(1)).map_while(move |_| {
            self.connection
                .get(queue_names.as_deref())
                .transpose()
                .map(|document| self.create_envelope(&document?))
        })
    }

    /// `findReceivedStamp($envelope)`.
    fn find_received_stamp(envelope: &Envelope) -> Result<MongoDbReceivedStamp> {
        envelope
            .last_of::<MongoDbReceivedStamp>(MongoDbReceivedStamp::CLASS)
            .ok_or_else(|| {
                MessengerException::new(
                    ExceptionClass::Logic,
                    "No MongoDbReceivedStamp found on the Envelope.",
                )
                .into_throwable()
            })
    }

    /// `createEnvelope($document)`.
    fn create_envelope(&self, document: &Document) -> Result<Envelope> {
        let document_id = match document.get("_id") {
            Some(Bson::ObjectId(id)) => ObjectId::from(*id).to_string(),
            Some(Bson::String(id)) => id.clone(),
            Some(id) => id.as_i64().map_or_else(String::new, |id| id.to_string()),
            None => String::new(),
        };
        let headers = document
            .get("headers")
            .and_then(Bson::as_document)
            .map_or(Value::Null, |headers| Value::Array(to_array(headers)));
        let encoded_envelope: PhpArray = [
            (
                Key::from("body"),
                document.get("body").map_or(Value::Null, to_value),
            ),
            (Key::from("headers"), headers),
        ]
        .into_iter()
        .collect();

        let envelope = match self.serializer.decode(&encoded_envelope) {
            Ok(envelope) => envelope,
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                // `MessageDecodingFailedException::wrap()`
                let exception = MessengerException::new(
                    ExceptionClass::MessageDecodingFailed(encoded_envelope),
                    e.message(),
                )
                .with_code(ops::to_int(&e.code()))
                .with_previous(e);
                Envelope::new(Arc::new(exception), vec![])
            }
            Err(e) => return Err(e),
        };

        let queue_name = document
            .get("queueName")
            .and_then(Bson::as_str)
            .map(str::to_owned);

        Ok(envelope
            .without_all(TransportMessageIdStamp::CLASS)
            .with(vec![
                stamp(MongoDbReceivedStamp::new(document_id.as_str(), queue_name)),
                stamp(TransportMessageIdStamp::new(Value::from(
                    document_id.as_str(),
                ))),
            ]))
    }
}

impl ReceiverInterface for MongoDbReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.envelopes(None, fetch_size.unwrap_or(1)).collect()
    }

    fn get_lazily<'a>(
        &'a self,
        queue_names: Option<&[String]>,
        fetch_size: i64,
    ) -> Option<LazyEnvelopes<'a>> {
        Some(Box::new(
            self.envelopes(queue_names.map(<[String]>::to_vec), fetch_size),
        ))
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .ack(Self::find_received_stamp(envelope)?.get_id())
            .map(|_| ())
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .reject(Self::find_received_stamp(envelope)?.get_id())
            .map(|_| ())
    }

    fn as_queue_receiver(&self) -> Option<&dyn QueueReceiverInterface> {
        Some(self)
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

impl QueueReceiverInterface for MongoDbReceiver {
    fn get_from_queues(
        &self,
        queue_names: &[String],
        fetch_size: Option<i64>,
    ) -> Result<Vec<Envelope>> {
        self.envelopes(Some(queue_names.to_vec()), fetch_size.unwrap_or(1))
            .collect()
    }
}

impl KeepaliveReceiverInterface for MongoDbReceiver {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.connection
            .keepalive(Self::find_received_stamp(envelope)?.get_id(), seconds)
    }
}

impl MessageCountAwareInterface for MongoDbReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.connection.get_message_count()
    }
}

impl ListableReceiverInterface for MongoDbReceiver {
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        self.all_lazily(limit).collect()
    }

    fn all_lazily(&self, limit: Option<i64>) -> LazyEnvelopes<'_> {
        match self.connection.find_all(limit) {
            Ok(documents) => Box::new(documents.map(|document| self.create_envelope(&document?))),
            Err(e) => Box::new(std::iter::once(Err(e))),
        }
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        let id = ops::to_string(id).unwrap_or_default();
        self.connection
            .find(&id.to_string_lossy())?
            .map(|document| self.create_envelope(&document))
            .transpose()
    }
}
