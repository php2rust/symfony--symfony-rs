//! Port of Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\BeanstalkdSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/beanstalkd-messenger Transport/BeanstalkdSender.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, ops};
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::stamp::{
    DelayStamp, ReceivedStamp, RedeliveryStamp, TransportMessageIdStamp, stamp,
};
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::beanstalkd_priority_stamp::BeanstalkdPriorityStamp;
use super::beanstalkd_tube_stamp::{BeanstalkdTubeStamp, register_classes};
use super::connection::ConnectionInterface;

/// Sends messages to a Beanstalkd tube.
pub struct BeanstalkdSender {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl BeanstalkdSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdSender";

    /// `new BeanstalkdSender($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        register_classes();
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
        }
    }
}

impl SenderInterface for BeanstalkdSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let encoded_message = self.serializer.encode(&envelope)?;
        let body = encoded_message
            .get(&Key::from("body"))
            .and_then(|body| ops::to_string(body).ok())
            .unwrap_or_default();
        let headers = match encoded_message.get(&Key::from("headers")) {
            Some(Value::Array(headers)) => headers.clone(),
            _ => PhpArray::new(),
        };
        let keep_headers = envelope.last(ReceivedStamp::CLASS).is_some()
            && envelope.last(RedeliveryStamp::CLASS).is_some();

        let tube = envelope
            .last_of::<BeanstalkdTubeStamp>(BeanstalkdTubeStamp::CLASS)
            .map(|stamp| stamp.tube);
        let id = self.connection.send(
            &body,
            &headers,
            envelope
                .last_of::<DelayStamp>(DelayStamp::CLASS)
                .map_or(0, |stamp| stamp.get_delay()),
            envelope
                .last_of::<BeanstalkdPriorityStamp>(BeanstalkdPriorityStamp::CLASS)
                .map(|stamp| stamp.priority),
            tube.as_deref(),
            keep_headers,
        )?;

        Ok(
            envelope.with(vec![stamp(TransportMessageIdStamp::new(Value::from(
                id.as_str(),
            )))]),
        )
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
