//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Transport\DoctrineReceiver.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-messenger Transport/DoctrineReceiver.php

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, LazyEnvelopes, ListableReceiverInterface,
    MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};

use super::connection::{ConnectionInterface, string_of, transport, wrap, wrap_dbal};
use super::dbal::{CONNECTION_LOST, DBAL_EXCEPTION, RETRYABLE_EXCEPTION};
use super::doctrine_received_stamp::DoctrineReceivedStamp;

const MAX_RETRIES: u32 = 3;
/// How long, in seconds, `ack()` and `reject()` wait for a lost connection
/// to come back: less than the 10 seconds supervisor gives a worker to stop
/// by default.
const RECONNECT_TIMEOUT: f64 = 5.0;
const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const MESSAGE_DECODING_FAILED_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

/// Reads messages from the table.
pub struct DoctrineReceiver {
    connection: Arc<dyn ConnectionInterface>,
    serializer: Arc<dyn SerializerInterface>,
    retrying_safety_counter: AtomicU32,
}

/// `MessageDecodingFailedException::wrap($encodedEnvelope, $message,
/// $code, $previous)`.
fn decoding_failed(
    encoded: &PhpArray,
    message: PhpString,
    code: i64,
    previous: Throwable,
) -> Envelope {
    let exception = MessengerException::new(
        ExceptionClass::MessageDecodingFailed(encoded.clone()),
        message,
    )
    .with_code(code)
    .with_previous(previous);
    Envelope::new(Arc::new(exception), Vec::new())
}

/// `random_int(-$randomness, +$randomness)`: the clock's nanoseconds
/// are random enough for a jitter.
fn jitter(randomness: i64) -> i64 {
    if randomness <= 0 {
        return 0;
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::from(d.subsec_nanos()));
    nanos % (2 * randomness + 1) - randomness
}

impl DoctrineReceiver {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Transport\\DoctrineReceiver";

    /// `new DoctrineReceiver($connection, $serializer)`: a `PhpSerializer`
    /// when none is given.
    pub fn new(
        connection: Arc<dyn ConnectionInterface>,
        serializer: Option<Arc<dyn SerializerInterface>>,
    ) -> Self {
        Self {
            connection,
            serializer: serializer.unwrap_or_else(|| Arc::new(PhpSerializer::new())),
            retrying_safety_counter: AtomicU32::new(0),
        }
    }

    /// `findDoctrineReceivedStampId($envelope)`.
    fn find_doctrine_received_stamp_id(envelope: &Envelope) -> Result<String> {
        envelope
            .last_of::<DoctrineReceivedStamp>(DoctrineReceivedStamp::CLASS)
            .map(|stamp| stamp.get_id().to_owned())
            .ok_or_else(|| {
                MessengerException::new(
                    ExceptionClass::Logic,
                    "No DoctrineReceivedStamp found on the Envelope.",
                )
                .into_throwable()
            })
    }

    /// `createEnvelopeFromData($data)`.
    fn create_envelope_from_data(&self, data: &PhpArray) -> Result<Envelope> {
        let id = data.get(&Key::from("id")).cloned().unwrap_or(Value::Null);
        let stamps: Vec<Stamp> = vec![
            stamp(DoctrineReceivedStamp::new(string_of(&id))),
            stamp(TransportMessageIdStamp::new(id)),
        ];

        let mut encoded = PhpArray::new();
        encoded.insert(
            "body",
            data.get(&Key::from("body")).cloned().unwrap_or(Value::Null),
        );
        encoded.insert(
            "headers",
            data.get(&Key::from("headers"))
                .cloned()
                .unwrap_or(Value::Null),
        );

        match self.serializer.decode(&encoded) {
            Ok(envelope) => Ok(envelope
                .without_all(TransportMessageIdStamp::CLASS)
                .with(stamps)),
            Err(e) if e.is_a(MESSAGE_DECODING_FAILED_EXCEPTION) => {
                let code = php2rs_compatibility_tools::value::ops::to_int(&e.code());
                Ok(decoding_failed(&encoded, e.message(), code, e).with(stamps))
            }
            Err(e) => Err(e),
        }
    }

    /// `withRetryableExceptionRetry($callable)`.
    fn with_retryable_exception_retry(&self, callable: &dyn Fn() -> Result<()>) -> Result<()> {
        let mut delay: i64 = 100;
        let multiplier = 2;
        let jitter_factor = 0.1;
        let mut retries = 0;
        let mut reconnected = false;

        loop {
            let Err(exception) = callable() else {
                return Ok(());
            };

            let transport_exception = exception.is_a(TRANSPORT_EXCEPTION);
            // Connection::ack() and reject() wrap DBAL exceptions in a TransportException
            let dbal_exception = if transport_exception {
                exception.previous()
            } else if exception.is_a(DBAL_EXCEPTION) {
                Some(Arc::clone(&exception))
            } else {
                return Err(exception);
            };
            let retryable = dbal_exception
                .as_ref()
                .is_some_and(|e| e.is_a(RETRYABLE_EXCEPTION));

            if retryable {
                retries += 1;
            }
            if retryable && retries <= MAX_RETRIES {
                delay *= multiplier;

                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_precision_loss,
                    reason = "(int) ($delay * $jitter) of a small delay"
                )]
                let randomness = (delay as f64 * jitter_factor) as i64;
                delay += jitter(randomness);

                std::thread::sleep(Duration::from_millis(delay.unsigned_abs()));
                continue;
            }

            // Losing an acknowledgement or a rejection to a database restart would get the message redelivered and handled again
            if !retryable
                && !reconnected
                && let Some(dbal_exception) = dbal_exception.filter(|e| e.is_a(DBAL_EXCEPTION))
                && self.wait_for_reconnection(&dbal_exception)?
            {
                reconnected = true;

                continue;
            }

            return Err(if transport_exception {
                exception
            } else {
                wrap(exception)
            });
        }
    }

    /// `waitForReconnection($exception)`: waits for the database to come
    /// back, up to the timeout, and tells whether the failed call can be
    /// replayed.
    fn wait_for_reconnection(&self, exception: &Throwable) -> Result<bool> {
        let deadline = php2rs_compatibility_tools::value::clock::microtime() + RECONNECT_TIMEOUT;
        let mut attempts = 0;

        while self.connection.close_if_disconnected()? {
            if php2rs_compatibility_tools::value::clock::microtime() >= deadline {
                return Ok(false);
            }

            sleep(1);
            attempts += 1;
        }

        // The database answered at once: replay the call only if DBAL already closed the lost connection
        Ok(0 < attempts || exception.is_a(CONNECTION_LOST))
    }
}

/// `sleep($seconds)`, under the mocked clock too.
fn sleep(seconds: u32) {
    if php2rs_compatibility_tools::value::clock::is_mocked() {
        php2rs_compatibility_tools::value::clock::sleep(i64::from(seconds));
    } else {
        std::thread::sleep(Duration::from_secs(u64::from(seconds)));
    }
}

impl ReceiverInterface for DoctrineReceiver {
    fn get(&self, fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        let fetch_size = fetch_size.map_or(1, |n| n.max(1));

        let doctrine_envelopes = match self.connection.get(fetch_size) {
            Ok(envelopes) => {
                self.retrying_safety_counter.store(0, Ordering::Relaxed); // reset counter
                envelopes
            }
            Err(exception) if exception.is_a(RETRYABLE_EXCEPTION) => {
                // Do nothing when RetryableException occurs less than "MAX_RETRIES"
                // as it will likely be resolved on the next call to get()
                // Problem with concurrent consumers and database deadlocks
                if self.retrying_safety_counter.fetch_add(1, Ordering::Relaxed) + 1 >= MAX_RETRIES {
                    self.retrying_safety_counter.store(0, Ordering::Relaxed); // reset counter
                    return Err(transport(exception.message(), Some(exception)));
                }

                return Ok(Vec::new());
            }
            Err(exception) if exception.is_a(DBAL_EXCEPTION) => {
                // Closing a lost connection lets the next call open a fresh one, instead of failing on the dead one
                self.connection.close_if_disconnected()?;

                return Err(wrap(exception));
            }
            Err(exception) => return Err(exception),
        };

        let Some(doctrine_envelopes) = doctrine_envelopes else {
            return Ok(Vec::new());
        };

        doctrine_envelopes
            .iter()
            .map(|data| self.create_envelope_from_data(data))
            .collect()
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.with_retryable_exception_retry(&|| {
            self.connection
                .ack(&Self::find_doctrine_received_stamp_id(envelope)?)
                .map(|_| ())
        })
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.with_retryable_exception_retry(&|| {
            self.connection
                .reject(&Self::find_doctrine_received_stamp_id(envelope)?)
                .map(|_| ())
        })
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

impl KeepaliveReceiverInterface for DoctrineReceiver {
    fn keepalive(&self, envelope: &Envelope, seconds: Option<i64>) -> Result<()> {
        self.connection
            .keepalive(&Self::find_doctrine_received_stamp_id(envelope)?, seconds)
    }
}

impl MessageCountAwareInterface for DoctrineReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.connection.get_message_count().map_err(wrap_dbal)
    }
}

impl ListableReceiverInterface for DoctrineReceiver {
    fn all(&self, limit: Option<i64>) -> Result<Vec<Envelope>> {
        self.all_lazily(limit).collect()
    }

    fn all_lazily(&self, limit: Option<i64>) -> LazyEnvelopes<'_> {
        if limit.is_none() {
            return Box::new(
                self.connection
                    .find_all_in_batches()
                    .map(|data| self.create_envelope_from_data(&data.map_err(wrap_dbal)?)),
            );
        }

        match self.connection.find_all(limit).map_err(wrap_dbal) {
            Ok(rows) => Box::new(
                rows.into_iter()
                    .map(|data| self.create_envelope_from_data(&data)),
            ),
            Err(e) => Box::new(std::iter::once(Err(e))),
        }
    }

    fn find(&self, id: &Value) -> Result<Option<Envelope>> {
        let Some(doctrine_envelope) = self.connection.find(id).map_err(wrap_dbal)? else {
            return Ok(None);
        };

        self.create_envelope_from_data(&doctrine_envelope).map(Some)
    }
}
