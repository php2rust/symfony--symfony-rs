//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsReceiver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, ops};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::amazon_sqs_received_stamp::AmazonSqsReceivedStamp;
use super::connection::{ConnectionInterface, is_async_aws_exception};

const MESSAGE_DECODING_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// `catch (AsyncAwsException $e) { throw new TransportException(
/// $e->getMessage(), 0, $e); }`.
pub(crate) fn wrap_async_aws(e: Throwable) -> Throwable {
    if is_async_aws_exception(&e) {
        let message: PhpString = e.message();
        MessengerException::new(ExceptionClass::Transport, message)
            .with_previous(e)
            .into_throwable()
    } else {
        e
    }
}

/// Receives messages from an Amazon SQS queue.
pub struct AmazonSqsReceiver {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl AmazonSqsReceiver {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsReceiver";

    /// `new AmazonSqsReceiver($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
        }
    }

    fn find_sqs_received_stamp_id(envelope: &Envelope) -> Result<String> {
        envelope
            .last_of::<AmazonSqsReceivedStamp>(AmazonSqsReceivedStamp::CLASS)
            .map(|stamp| stamp.get_id().to_owned())
            .ok_or_else(|| {
                MessengerException::new(
                    ExceptionClass::Logic,
                    "No AmazonSqsReceivedStamp found on the Envelope.",
                )
                .into_throwable()
            })
    }
}

impl ReceiverInterface for AmazonSqsReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let fetch_size = fetch_size.map_or(1, |size| size.max(1));
        let Some(sqs_envelopes) = self.connection.get(fetch_size).map_err(wrap_async_aws)? else {
            return Ok(Vec::new());
        };

        let mut envelopes = Vec::with_capacity(sqs_envelopes.len());
        for sqs_envelope in sqs_envelopes {
            let stamps: Vec<Stamp> = vec![
                stamp(
                    AmazonSqsReceivedStamp::new(sqs_envelope.id.as_str())
                        .with_system_attributes(sqs_envelope.system_attributes),
                ),
                stamp(TransportMessageIdStamp::new(Value::from(
                    sqs_envelope.id.as_str(),
                ))),
            ];

            let mut data = PhpArray::new();
            data.insert("body", Value::String(sqs_envelope.body));
            data.insert("headers", Value::Array(sqs_envelope.headers));

            match self.serializer.decode(&data) {
                Ok(envelope) => envelopes.push(
                    envelope
                        .without_all(TransportMessageIdStamp::CLASS)
                        .with(stamps),
                ),
                Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                    let code = ops::to_int(&e.code());
                    let message: PhpString = e.message();
                    let exception = MessengerException::new(
                        ExceptionClass::MessageDecodingFailed(data),
                        message,
                    )
                    .with_code(code)
                    .with_previous(e);
                    envelopes.push(Envelope::new(Arc::new(exception), Vec::new()).with(stamps));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(envelopes)
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .delete(&Self::find_sqs_received_stamp_id(envelope)?)
            .map_err(wrap_async_aws)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .reject(&Self::find_sqs_received_stamp_id(envelope)?)
            .map_err(wrap_async_aws)
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for AmazonSqsReceiver {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.connection
            .keepalive(&Self::find_sqs_received_stamp_id(envelope)?, seconds)
            .map_err(wrap_async_aws)
    }
}

impl MessageCountAwareInterface for AmazonSqsReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.connection.get_message_count().map_err(wrap_async_aws)
    }
}
