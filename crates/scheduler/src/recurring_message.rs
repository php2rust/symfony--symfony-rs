//! Port of Symfony\Component\Scheduler\RecurringMessage.php: a message and
//! the trigger that says when it runs.
//!
//! A recurring message is a shared object (`Arc`): a schedule, a heap and
//! a test hold the same one, and its id is computed once.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler RecurringMessage.php

use std::fmt;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Object, Value};

use crate::exception::{Error, Result};
use crate::generator::message_context::MessageContext;
use crate::trigger::abstract_decorated_trigger::inner;
use crate::trigger::cron_expression_trigger::{CronExpressionTrigger, TimeZone, is_hashed};
use crate::trigger::jitter_trigger::JitterTrigger;
use crate::trigger::message_provider_interface::{
    MessageProvider, MessageProviderInterface, Messages,
};
use crate::trigger::periodical_trigger::{DateInput, Frequency, PeriodicalTrigger};
use crate::trigger::static_message_provider::StaticMessageProvider;
use crate::trigger::trigger_interface::Trigger;

/// The `MessageProviderInterface|object $message` argument.
#[derive(Debug, Clone)]
pub enum Message {
    /// A static message, dispatched on every run.
    Object(Object),
    /// A provider that gives the messages of each run.
    Provider(MessageProvider),
}

impl From<Object> for Message {
    fn from(object: Object) -> Self {
        Self::Object(object)
    }
}

impl From<MessageProvider> for Message {
    fn from(provider: MessageProvider) -> Self {
        Self::Provider(provider)
    }
}

struct Inner {
    trigger: Trigger,
    provider: MessageProvider,
    id: OnceLock<String>,
}

/// `RecurringMessage`.
#[derive(Clone)]
pub struct RecurringMessage(Arc<Inner>);

impl fmt::Debug for RecurringMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecurringMessage")
            .field("trigger", &self.0.trigger)
            .field("provider", &self.0.provider)
            .finish_non_exhaustive()
    }
}

/// `hash('crc32c', $data)`: CRC-32C (Castagnoli), as 8 lowercase hex
/// digits.
fn crc32c_hex(data: &[u8]) -> String {
    let mut crc = !0_u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0x82f6_3b78
            } else {
                crc >> 1
            };
        }
    }
    format!("{:08x}", !crc)
}

/// `$message instanceof Envelope ? $message->getMessage() : $message`.
fn unwrap(message: &Object) -> Object {
    #[cfg(feature = "messenger")]
    if let Some(envelope) = message.downcast_ref::<symfony_messenger::Envelope>() {
        return Arc::clone(envelope.get_message());
    }
    Arc::clone(message)
}

impl RecurringMessage {
    /// `RecurringMessage::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\RecurringMessage";

    fn from_parts(trigger: Trigger, provider: MessageProvider) -> Self {
        Self(Arc::new(Inner {
            trigger,
            provider,
            id: OnceLock::new(),
        }))
    }

    /// `RecurringMessage::every($frequency, $message, $from, $until)`;
    /// `until` defaults to `new \DateTimeImmutable('3000-01-01')`.
    ///
    /// # Errors
    ///
    /// What `new PeriodicalTrigger()` throws.
    pub fn every(
        frequency: impl Into<Frequency>,
        message: impl Into<Message>,
        from: Option<DateInput>,
        until: Option<DateInput>,
    ) -> Result<Self> {
        let trigger = PeriodicalTrigger::new(frequency.into(), from, until)?;
        Ok(Self::trigger(Arc::new(trigger), message))
    }

    /// `RecurringMessage::cron($expression, $message, $timezone)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a hashed expression whose message
    /// is not stringable, or what `CronExpressionTrigger::fromSpec()`
    /// throws.
    pub fn cron(
        expression: &str,
        message: impl Into<Message>,
        timezone: Option<TimeZone>,
    ) -> Result<Self> {
        let message = message.into();
        // A hashed part starts a field ("#", "#(0-2)", "#daily"...);
        // "1#2" is the standard "nth weekday" syntax.
        if !is_hashed(expression) {
            let trigger = CronExpressionTrigger::from_spec(expression, None, timezone)?;
            return Ok(Self::trigger(Arc::new(trigger), message));
        }

        let context = match &message {
            Message::Object(object) => unwrap(object).to_php_string(),
            Message::Provider(provider) => provider.to_php_string().map(Into::into),
        };
        let Some(context) = context else {
            return Err(Error::invalid_argument(
                "A message must be stringable to use \"hashed\" cron expressions.",
            ));
        };
        let context = context.to_string_lossy().into_owned();
        let trigger = CronExpressionTrigger::from_spec(expression, Some(&context), timezone)?;
        Ok(Self::trigger(Arc::new(trigger), message))
    }

    /// `RecurringMessage::trigger($trigger, $message)`.
    ///
    pub fn trigger(trigger: Trigger, message: impl Into<Message>) -> Self {
        let message = match message.into() {
            Message::Provider(provider) => return Self::from_parts(trigger, provider),
            Message::Object(object) => object,
        };

        let subject = unwrap(&message);
        let mut description = subject.class().to_owned();
        if let Some(text) = subject.to_php_string() {
            description.push_str(" (");
            description.push_str(&text.to_string_lossy());
            description.push(')');
        }

        let serialized = php2rs_compatibility_tools::value::serialize::serialize(&Value::Object(
            Arc::clone(&message),
        ));
        let hash = twox_hash::XxHash3_128::oneshot(serialized.as_bytes()).to_be_bytes();
        let id: String = php2rs_compatibility_tools::value::base64::encode(&hash)
            .chars()
            .take(7)
            .map(|c| match c {
                '/' => '.',
                '+' => '_',
                c => c,
            })
            .collect();

        let provider = StaticMessageProvider::new(vec![message], id, description);
        Self::from_parts(trigger, Arc::new(provider))
    }

    /// `withJitter($maxSeconds)`.
    #[must_use]
    pub fn with_jitter(&self, max_seconds: i64) -> Self {
        let trigger = JitterTrigger::new(Arc::clone(&self.0.trigger), Some(max_seconds));
        Self::from_parts(Arc::new(trigger), Arc::clone(&self.0.provider))
    }

    /// `getId()`: unique identifier for this message's context.
    pub fn get_id(&self) -> String {
        self.0
            .id
            .get_or_init(|| {
                let trigger = inner(&self.0.trigger);
                let timezone = trigger
                    .downcast_ref::<CronExpressionTrigger>()
                    .and_then(CronExpressionTrigger::get_timezone);
                let bounds = trigger
                    .downcast_ref::<PeriodicalTrigger>()
                    .map(PeriodicalTrigger::get_schedule_bounds);
                let data = [
                    self.0.provider.class().to_owned(),
                    self.0.provider.get_id(),
                    self.0.trigger.class().to_owned(),
                    self.0.trigger.to_php_string(),
                    timezone.unwrap_or_default().to_owned(),
                    bounds.unwrap_or_default().to_owned(),
                ]
                .concat();
                crc32c_hex(data.as_bytes())
            })
            .clone()
    }

    /// `getMessages($context)`.
    pub fn get_messages(&self, context: &MessageContext) -> Messages {
        self.0.provider.get_messages(context)
    }

    /// `getProvider()`.
    pub fn get_provider(&self) -> &MessageProvider {
        &self.0.provider
    }

    /// `getTrigger()`.
    pub fn get_trigger(&self) -> &Trigger {
        &self.0.trigger
    }

    /// `$a === $b`.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl MessageProviderInterface for RecurringMessage {
    fn get_messages(&self, context: &MessageContext) -> Messages {
        Self::get_messages(self, context)
    }

    fn get_id(&self) -> String {
        Self::get_id(self)
    }

    fn class(&self) -> &str {
        Self::CLASS
    }
}
