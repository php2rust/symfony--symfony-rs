//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsSender.php

use std::sync::Arc;

use php_value::{Key, PhpArray, PhpString, Value, base64, ops};
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::stamp::DelayStamp;
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::serialization::SerializerInterface;

use super::amazon_sqs_fifo_stamp::AmazonSqsFifoStamp;
use super::amazon_sqs_receiver::wrap_async_aws;
use super::amazon_sqs_xray_trace_header_stamp::AmazonSqsXrayTraceHeaderStamp;
use super::connection::ConnectionInterface;

/// Whether `preg_match('/[^\x20-\x{D7FF}\xA\xD\x9\x{E000}-\x{FFFD}\x{10000}-\x{10FFFF}]/u',
/// $body)` matches: a character SQS refuses in a message body. A body that
/// is not UTF-8 makes `preg_match()` fail, so it does not match.
fn has_invalid_character(body: &[u8]) -> bool {
    std::str::from_utf8(body).is_ok_and(|body| {
        body.chars().any(|c| {
            !matches!(c,
                '\u{20}'..='\u{D7FF}'
                | '\n' | '\r' | '\t'
                | '\u{E000}'..='\u{FFFD}'
                | '\u{10000}'..='\u{10FFFF}')
        })
    })
}

/// Sends messages to an Amazon SQS queue.
pub struct AmazonSqsSender {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
}

impl AmazonSqsSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsSender";

    /// `new AmazonSqsSender($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Self {
        Self {
            connection,
            serializer,
        }
    }

    /// `complyWithAmazonSqsRequirements($encodedMessage)`: the body, in
    /// base64 when SQS would refuse it.
    ///
    /// See <https://docs.aws.amazon.com/AWSSimpleQueueService/latest/APIReference/API_SendMessage.html>.
    fn comply_with_amazon_sqs_requirements(body: PhpString) -> PhpString {
        if has_invalid_character(body.as_bytes()) {
            return PhpString::from(base64::encode(body.as_bytes()));
        }

        body
    }
}

impl SenderInterface for AmazonSqsSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        let encoded_message = self.serializer.encode(&envelope)?;
        let body = encoded_message
            .get(&Key::from("body"))
            .and_then(|body| ops::to_string(body).ok())
            .unwrap_or_default();
        let body = Self::comply_with_amazon_sqs_requirements(body);
        let headers = match encoded_message.get(&Key::from("headers")) {
            Some(Value::Array(headers)) => headers.clone(),
            _ => PhpArray::new(),
        };

        // (int) ceil($delayStamp->getDelay() / 1000)
        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            reason = "PHP divides the delay as a float and casts the ceiling back to int"
        )]
        let delay = envelope
            .last_of::<DelayStamp>(DelayStamp::CLASS)
            .map(|stamp| (stamp.get_delay() as f64 / 1000.0).ceil() as i64);

        let fifo = envelope.last_of::<AmazonSqsFifoStamp>(AmazonSqsFifoStamp::CLASS);
        let message_group_id = fifo
            .as_ref()
            .and_then(AmazonSqsFifoStamp::get_message_group_id);
        let message_deduplication_id = fifo
            .as_ref()
            .and_then(AmazonSqsFifoStamp::get_message_deduplication_id);

        let xray =
            envelope.last_of::<AmazonSqsXrayTraceHeaderStamp>(AmazonSqsXrayTraceHeaderStamp::CLASS);
        let xray_trace_id = xray
            .as_ref()
            .map(AmazonSqsXrayTraceHeaderStamp::get_trace_id);

        self.connection
            .send(
                &body,
                &headers,
                delay,
                message_group_id,
                message_deduplication_id,
                xray_trace_id,
            )
            .map_err(wrap_async_aws)?;

        Ok(envelope)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
