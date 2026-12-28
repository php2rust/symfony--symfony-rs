//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\BeanstalkdReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/beanstalkd-messenger Transport/BeanstalkdReceiver.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, ops};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result};
use symfony_messenger::stamp::{SentForRetryStamp, Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::beanstalkd_priority_stamp::BeanstalkdPriorityStamp;
use super::beanstalkd_received_stamp::BeanstalkdReceivedStamp;
use super::connection::ConnectionInterface;

const MESSAGE_DECODING_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// Receives messages from a Beanstalkd tube.
pub struct BeanstalkdReceiver {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl BeanstalkdReceiver {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdReceiver";

    /// `new BeanstalkdReceiver($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
        }
    }

    fn find_beanstalkd_received_stamp_id(envelope: &Envelope) -> Result<String> {
        envelope
            .last_of::<BeanstalkdReceivedStamp>(BeanstalkdReceivedStamp::CLASS)
            .map(|stamp| stamp.get_id().to_owned())
            .ok_or_else(|| {
                MessengerException::new(
                    ExceptionClass::Logic,
                    "No BeanstalkdReceivedStamp found on the Envelope.",
                )
                .into_throwable()
            })
    }
}

impl ReceiverInterface for BeanstalkdReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let Some(beanstalkd_envelope) = self.connection.get()? else {
            return Ok(Vec::new());
        };

        let stamps: Vec<Stamp> = vec![
            stamp(BeanstalkdReceivedStamp::new(
                beanstalkd_envelope.id.as_str(),
                self.connection.get_tube(),
            )),
            stamp(TransportMessageIdStamp::new(Value::from(
                beanstalkd_envelope.id.as_str(),
            ))),
            stamp(BeanstalkdPriorityStamp::new(
                self.connection
                    .get_message_priority(&beanstalkd_envelope.id)?,
            )),
        ];

        let mut data = PhpArray::new();
        data.insert(
            "body",
            beanstalkd_envelope.body.map_or(Value::Null, Value::String),
        );
        data.insert(
            "headers",
            beanstalkd_envelope
                .headers
                .map_or(Value::Null, Value::Array),
        );

        match self.serializer.decode(&data) {
            Ok(envelope) => Ok(vec![
                envelope
                    .without_all(TransportMessageIdStamp::CLASS)
                    .with(stamps),
            ]),
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                let code = ops::to_int(&e.code());
                let message: PhpString = e.message();
                let exception =
                    MessengerException::new(ExceptionClass::MessageDecodingFailed(data), message)
                        .with_code(code)
                        .with_previous(e);
                Ok(vec![
                    Envelope::new(Arc::new(exception), Vec::new()).with(stamps),
                ])
            }
            Err(e) => Err(e),
        }
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.connection
            .ack(&Self::find_beanstalkd_received_stamp_id(envelope)?)
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.connection.reject(
            &Self::find_beanstalkd_received_stamp_id(envelope)?,
            envelope
                .last_of::<BeanstalkdPriorityStamp>(BeanstalkdPriorityStamp::CLASS)
                .map(|stamp| stamp.priority),
            envelope
                .last_of::<SentForRetryStamp>(SentForRetryStamp::CLASS)
                .is_some_and(|stamp| *stamp.is_sent()),
        )
    }

    fn as_keepalive_receiver(&self) -> Option<&dyn KeepaliveReceiverInterface> {
        Some(self)
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        Some(self)
    }
}

impl KeepaliveReceiverInterface for BeanstalkdReceiver {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.connection
            .keepalive(&Self::find_beanstalkd_received_stamp_id(envelope)?, seconds)
    }
}

impl MessageCountAwareInterface for BeanstalkdReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.connection.get_message_count()
    }
}
