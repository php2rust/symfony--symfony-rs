//! Port of Symfony\Component\Messenger\Transport\Sender\OutboxSender.php:
//! stores new messages in an outbox transport instead of sending them to
//! their target transport.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Transport/Sender/OutboxSender.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64};

use super::sender::{BatchSenderInterface, KeyedEnvelopes, Sender, SenderInterface};
use super::serialization::classes;
use crate::Envelope;
use crate::exception::{
    BatchSendFailedException, ExceptionClass, MessengerException, Result, WrappedList, downcast,
    thrown,
};
use crate::stamp::{
    DelayStamp, ErrorDetailsStamp, OutboxStamp, ReceivedStamp, RedeliveryStamp,
    SENDER_STAMP_INTERFACE, SentToFailureTransportStamp, Stamp,
};

/// `OutboxSender` (final).
#[derive(Clone)]
pub struct OutboxSender {
    target: Sender,
    outbox: Sender,
    target_name: String,
    outbox_name: String,
    failure_transport_name: Option<String>,
}

impl fmt::Debug for OutboxSender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OutboxSender")
            .field("target_name", &self.target_name)
            .field("outbox_name", &self.outbox_name)
            .finish_non_exhaustive()
    }
}

impl OutboxSender {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Transport\\Sender\\OutboxSender";

    /// `new OutboxSender($target, $outbox, $targetName, $outboxName,
    /// $failureTransportName)`: the last one is the failure transport of
    /// the outbox transport.
    pub fn new(
        target: Sender,
        outbox: Sender,
        target_name: impl Into<String>,
        outbox_name: impl Into<String>,
        failure_transport_name: Option<String>,
    ) -> Self {
        Self {
            target,
            outbox,
            target_name: target_name.into(),
            outbox_name: outbox_name.into(),
            failure_transport_name,
        }
    }

    /// `canForward($envelope)`: whether a received message that carries an
    /// `OutboxStamp` was stored by this outbox.
    pub fn can_forward(&self, envelope: &Envelope) -> bool {
        let Some(received) = envelope.last_of::<ReceivedStamp>(ReceivedStamp::CLASS) else {
            return false;
        };
        let transport_name = received.get_transport_name();

        if self.outbox_name == *transport_name {
            return true;
        }

        // retrying the failure transport gives back the messages that the outbox failed to forward
        self.failure_transport_name.as_ref() == Some(transport_name)
            && envelope
                .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
                .is_some_and(|stamp| *stamp.get_original_receiver_name() == self.outbox_name)
    }

    fn stamp_for_outbox(&self, envelope: &Envelope) -> Envelope {
        let mut sender_stamps = PhpArray::new();

        // the serializer of the outbox drops non-sendable stamps
        for (class, stamps) in envelope.all() {
            if stamps
                .first()
                .is_some_and(|stamp| stamp.instance_of(SENDER_STAMP_INTERFACE))
            {
                let list =
                    Value::Array(PhpArray::list(
                        stamps.iter().map(|stamp| {
                            Value::Object(
                                Arc::clone(stamp) as php2rs_compatibility_tools::value::Object
                            )
                        }),
                    ));
                sender_stamps.insert(
                    class.as_str(),
                    Value::from(base64::encode(
                        &php2rs_compatibility_tools::value::serialize::serialize(&list),
                    )),
                );
            }
        }

        envelope.with_stamp(OutboxStamp::new(self.target_name.clone(), sender_stamps))
    }
}

fn is_new(envelope: &Envelope) -> bool {
    envelope.last(OutboxStamp::CLASS).is_none() && envelope.last(RedeliveryStamp::CLASS).is_none()
}

fn restore_sender_stamps(envelope: &Envelope, outbox_stamp: &OutboxStamp) -> Result<Envelope> {
    let mut envelope = envelope.clone();
    for (class, serialized_stamps) in outbox_stamp.get_sender_stamps() {
        let class = Value::from(class.clone())
            .to_php_string()
            .map_or_else(String::new, |class| class.to_string_lossy().into_owned());
        // nothing but the sender stamp class named by the key can be unserialized
        let stamps = match serialized_stamps {
            Value::String(serialized) => unserialize_stamps(&class, serialized)?,
            _ => None,
        };
        let Some(stamps) = stamps.filter(|stamps| !stamps.is_empty()) else {
            return Err(MessengerException::new(
                ExceptionClass::UnrecoverableMessageHandling,
                format!("The outbox stamp of the message carries invalid \"{class}\" stamps."),
            )
            .into());
        };

        envelope = envelope.without_all(&class).with(stamps);
    }

    Ok(envelope)
}

/// The stamps of one sender stamp class, or `None` for data that is not a
/// list of such stamps.
fn unserialize_stamps(class: &str, serialized: &PhpString) -> Result<Option<Vec<Stamp>>> {
    let Some(serialized) = base64::decode_strict(serialized.as_bytes()) else {
        return Ok(None);
    };
    let Some(Value::Array(stamps)) =
        classes::unserialize_only(&serialized, class).map_err(|e| thrown(&e.class, e.message))?
    else {
        return Ok(None);
    };
    Ok(stamps
        .values()
        .map(|stamp| match stamp {
            Value::Object(object) => classes::to_stamp(object).filter(|stamp| {
                stamp.class() == class && stamp.instance_of(SENDER_STAMP_INTERFACE)
            }),
            _ => None,
        })
        .collect())
}

impl SenderInterface for OutboxSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        if let Some(outbox_stamp) = envelope.last_of::<OutboxStamp>(OutboxStamp::CLASS) {
            // the outbox served the delay and the retry history belongs to the relay
            let mut envelope = envelope;
            for class in [
                OutboxStamp::CLASS,
                DelayStamp::CLASS,
                RedeliveryStamp::CLASS,
                ErrorDetailsStamp::CLASS,
                SentToFailureTransportStamp::CLASS,
            ] {
                envelope = envelope.without_all(class);
            }

            // the relay worker acks the returned envelope on the outbox transport,
            // so the message id given by the target must not shadow the outbox one
            self.target
                .send(restore_sender_stamps(&envelope, &outbox_stamp)?)?;

            return Ok(envelope);
        }

        if envelope.last(RedeliveryStamp::CLASS).is_some() {
            return self.target.send(envelope);
        }

        Ok(self
            .outbox
            .send(self.stamp_for_outbox(&envelope))?
            .without_all(OutboxStamp::CLASS))
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        Some(self)
    }

    fn as_outbox_sender(&self) -> Option<&OutboxSender> {
        Some(self)
    }
}

impl BatchSenderInterface for OutboxSender {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        let mut sent = KeyedEnvelopes::new();
        let mut exceptions = WrappedList::new();
        let new: KeyedEnvelopes = envelopes
            .iter()
            .filter(|(_, envelope)| is_new(envelope))
            .map(|(key, envelope)| (key.clone(), self.stamp_for_outbox(envelope)))
            .collect();

        // storing first keeps an exception other than BatchSendFailedException meaning that no envelope was sent
        if !new.is_empty()
            && let Some(outbox) = self.outbox.as_batch_sender()
        {
            match outbox.send_batch(new) {
                Ok(stored) => sent = stored,
                Err(e) => {
                    let Some(failed) = downcast::<BatchSendFailedException>(&e) else {
                        return Err(e);
                    };
                    sent = failed.get_envelopes().to_vec();
                    exceptions = failed.get_exceptions().to_vec();
                }
            }
            for (_, envelope) in &mut sent {
                *envelope = envelope.without_all(OutboxStamp::CLASS);
            }
        }

        let done = |key: &Key, sent: &KeyedEnvelopes, exceptions: &WrappedList| {
            sent.iter().any(|(k, _)| k == key) || exceptions.iter().any(|(k, _)| k == key)
        };
        let mut remaining = envelopes
            .into_iter()
            .filter(|(key, _)| !done(key, &sent, &exceptions))
            .collect::<Vec<_>>()
            .into_iter();
        while let Some((key, envelope)) = remaining.next() {
            match self.send(envelope) {
                Ok(envelope) => sent.push((key, envelope)),
                Err(e) => {
                    exceptions.extend(
                        std::iter::once(key)
                            .chain(remaining.map(|(key, _)| key))
                            .map(|key| (key, Arc::clone(&e))),
                    );
                    break;
                }
            }
        }

        if !exceptions.is_empty() {
            return Err(BatchSendFailedException::new(sent, exceptions).into_throwable());
        }

        Ok(sent)
    }
}
