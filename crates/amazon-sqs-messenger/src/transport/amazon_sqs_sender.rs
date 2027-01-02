//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsSender.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsSender.php

use std::sync::Arc;

use async_aws_core::SharedLogger;
use php2rs_compatibility_tools::hash::{Output, hash};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64, ops};
use psr_log::ContextValue;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{BatchSendFailedException, Result, Throwable};
use symfony_messenger::stamp::{DelayStamp, RedeliveryStamp};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::serialization::SerializerInterface;

use super::amazon_sqs_fair_queue_stamp::AmazonSqsFairQueueStamp;
use super::amazon_sqs_fifo_stamp::AmazonSqsFifoStamp;
use super::amazon_sqs_receiver::wrap_async_aws;
use super::amazon_sqs_xray_trace_header_stamp::AmazonSqsXrayTraceHeaderStamp;
use super::connection::{ConnectionInterface, SqsMessage};
use super::sender_stamps::register_classes;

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
    logger: Option<SharedLogger>,
}

impl AmazonSqsSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsSender";

    /// `new AmazonSqsSender($connection, $serializer)`.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Arc<dyn SerializerInterface>,
    ) -> Self {
        register_classes();
        Self {
            connection,
            serializer,
            logger: None,
        }
    }

    /// The constructor's `$logger`.
    #[must_use]
    pub fn with_logger(mut self, logger: Option<SharedLogger>) -> Self {
        self.logger = logger;
        self
    }

    /// `getMessage($envelope)`.
    fn get_message(&self, envelope: &Envelope) -> Result<SqsMessage> {
        let encoded_message = self.serializer.encode(envelope)?;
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
        let mut message_group_id = fifo
            .as_ref()
            .and_then(|stamp| stamp.get_message_group_id().map(str::to_owned));
        let message_deduplication_id = fifo
            .as_ref()
            .and_then(|stamp| stamp.get_message_deduplication_id().map(str::to_owned));
        let retry_count = RedeliveryStamp::get_retry_count_from_envelope(envelope);
        let message_deduplication_id = match message_deduplication_id {
            // SQS still remembers the original ID after the message has been received and deleted.
            Some(id) if 0 < retry_count => Some(
                hash(
                    b"sha256",
                    format!("{id}:{retry_count}").as_bytes(),
                    Output::Hex,
                )
                .map_err(|e| Arc::new(e) as Throwable)?
                .to_string_lossy()
                .into_owned(),
            ),
            id => id,
        };

        if let Some(fair) =
            envelope.last_of::<AmazonSqsFairQueueStamp>(AmazonSqsFairQueueStamp::CLASS)
        {
            if fifo.is_none() {
                message_group_id = Some(fair.get_message_group_id().to_owned());
            } else if let Some(logger) = &self.logger {
                logger.debug(
                    "Ignoring the \"{fair_stamp}\" of message \"{class}\": a \"{fifo_stamp}\" is also present and takes precedence.",
                    vec![
                        (
                            "fair_stamp".to_owned(),
                            ContextValue::from(Value::from(AmazonSqsFairQueueStamp::CLASS)),
                        ),
                        (
                            "fifo_stamp".to_owned(),
                            ContextValue::from(Value::from(AmazonSqsFifoStamp::CLASS)),
                        ),
                        (
                            "class".to_owned(),
                            ContextValue::from(Value::from(envelope.get_message().class())),
                        ),
                    ],
                );
            }
        }

        let xray_trace_id = envelope
            .last_of::<AmazonSqsXrayTraceHeaderStamp>(AmazonSqsXrayTraceHeaderStamp::CLASS)
            .map(|stamp| stamp.get_trace_id().to_owned());

        Ok(SqsMessage {
            body,
            headers,
            delay,
            message_group_id,
            message_deduplication_id,
            xray_trace_id,
        })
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
        let message = self.get_message(&envelope)?;
        self.connection.send(&message).map_err(wrap_async_aws)?;

        Ok(envelope)
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }
}

impl BatchSenderInterface for AmazonSqsSender {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        let messages = envelopes
            .iter()
            .map(|(key, envelope)| Ok((key.clone(), self.get_message(envelope)?)))
            .collect::<Result<Vec<_>>>()?;

        let exceptions = self
            .connection
            .send_batch(&messages)
            .map_err(wrap_async_aws)?;

        if !exceptions.is_empty() {
            let sent = envelopes
                .into_iter()
                .filter(|(key, _)| !exceptions.iter().any(|(failed, _)| failed == key))
                .collect();
            return Err(BatchSendFailedException::new(sent, exceptions).into_throwable());
        }

        Ok(envelopes)
    }
}
