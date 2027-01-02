//! Port of Symfony\Component\Mailer\Transport\AbstractTransport.php: what
//! every transport does around `doSend()`: the copy of the message and
//! envelope, the `MessageEvent`, `SentMessageEvent` and
//! `FailedMessageEvent`, and the throttling of `setMaxPerSecond()`.
//!
//! A transport holds an [`AbstractTransport`] and calls
//! [`AbstractTransport::send`] with its `doSend()` and its name
//! (`(string) $this`). A twig-bridge `TemplatedEmail` is an `Email` with
//! a subclass state ([`symfony_mime::EmailSubclass`]).
//!
//! The class that extends `AbstractTransport` says its name with
//! [`AbstractTransport::with_class`], and that it implements
//! `RemoteTemplateTransportInterface` with
//! [`AbstractTransport::with_remote_templates`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/AbstractTransport.php Transport/RemoteTemplateTransportInterface.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(not(feature = "clock"))]
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use psr_log::{LoggerInterface, NullLogger};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mime::header::Headers;
use symfony_mime::{Address, AnyMessage};
#[cfg(feature = "rate-limiter")]
use symfony_rate_limiter::RateLimiterFactoryInterface;

use crate::envelope::Envelope;
use crate::event::{FailedMessageEvent, MessageEvent, SentMessageEvent};
use crate::exception::{Error, Result};
use crate::header::TrackingHeader;
use crate::remote_template_email::RemoteTemplateEmailExt;
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};

/// The class of `message` when it is a twig-bridge `TemplatedEmail`
/// that is not rendered (`$message instanceof TemplatedEmail &&
/// !$message->isRendered()`).
fn unrendered_templated_email(message: &SharedMessage) -> Option<&'static str> {
    match &*message.lock() {
        AnyMessage::Email(email)
            if email.is_a(TEMPLATED_EMAIL)
                && email
                    .subclass()
                    .is_some_and(|subclass| !subclass.is_rendered()) =>
        {
            Some(email.class())
        }
        _ => None,
    }
}

/// `Symfony\Bridge\Twig\Mime\TemplatedEmail`.
const TEMPLATED_EMAIL: &str = "Symfony\\Bridge\\Twig\\Mime\\TemplatedEmail";

/// `AbstractTransport::class`.
const CLASS: &str = "Symfony\\Component\\Mailer\\Transport\\AbstractTransport";

/// `microtime(true)`.
pub(crate) fn microtime() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// The time that the throttling reads: the global clock's with the feature
/// `clock` (PHP's `class_exists(Clock::class)`), else `microtime(true)`.
#[cfg(feature = "clock")]
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP adds the int timestamp to the float fraction"
)]
pub(crate) fn clock_microtime() -> f64 {
    let now = symfony_clock::Clock::get().now();
    now.get_timestamp() as f64 + f64::from(now.get_microsecond()) / 1e6
}

/// The same without the clock component.
#[cfg(not(feature = "clock"))]
pub(crate) fn clock_microtime() -> f64 {
    microtime()
}

/// `$clock->sleep($seconds)`, or `usleep()` without the clock component.
fn clock_sleep(seconds: f64) {
    #[cfg(feature = "clock")]
    {
        // the global clock refuses no positive number of seconds
        let _ = symfony_clock::Clock::get().sleep(symfony_clock::Seconds::from(seconds));
    }
    #[cfg(not(feature = "clock"))]
    std::thread::sleep(Duration::from_secs_f64(seconds));
}

#[derive(Debug, Default)]
struct Throttle {
    rate: f64,
    last_sent: f64,
}

/// A transport's `addTrackingHeaders($headers)`: replaces the `X-Track`
/// header with the headers of the provider.
pub type TrackingHeaders = fn(&mut Headers) -> symfony_mime::Result<()>;

/// `abstract class AbstractTransport`: its state.
pub struct AbstractTransport {
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    logger: Arc<dyn LoggerInterface>,
    throttle: Mutex<Throttle>,
    class: &'static str,
    remote_templates: bool,
    tracking_headers: Option<TrackingHeaders>,
    #[cfg(feature = "rate-limiter")]
    rate_limiter_factory: Mutex<Option<Arc<dyn RateLimiterFactoryInterface>>>,
}

impl fmt::Debug for AbstractTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rate = self
            .throttle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .rate;
        f.debug_struct("AbstractTransport")
            .field("dispatcher", &self.dispatcher.is_some())
            .field("rate", &rate)
            .field("class", &self.class)
            .field("remote_templates", &self.remote_templates)
            .finish_non_exhaustive()
    }
}

impl Default for AbstractTransport {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl AbstractTransport {
    /// `__construct($dispatcher, $logger)`: a `NullLogger` by default.
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            dispatcher,
            logger: logger.unwrap_or_else(|| Arc::new(NullLogger)),
            throttle: Mutex::new(Throttle::default()),
            class: CLASS,
            remote_templates: false,
            tracking_headers: None,
            #[cfg(feature = "rate-limiter")]
            rate_limiter_factory: Mutex::new(None),
        }
    }

    /// The state of the transport class `class`, which the exception for a
    /// remote template names.
    #[must_use]
    pub const fn with_class(mut self, class: &'static str) -> Self {
        self.class = class;
        self
    }

    pub(crate) const fn set_class(&mut self, class: &'static str) {
        self.class = class;
    }

    /// The state of a class that implements
    /// `RemoteTemplateTransportInterface`: it sends an e-mail that the
    /// provider renders from its own template.
    #[must_use]
    pub const fn with_remote_templates(mut self) -> Self {
        self.remote_templates = true;
        self
    }

    /// The state of a class that overrides `addTrackingHeaders()`, for a
    /// transport that sends the tracking flags as headers of the provider.
    #[must_use]
    pub const fn with_tracking_headers(mut self, tracking_headers: TrackingHeaders) -> Self {
        self.set_tracking_headers(tracking_headers);
        self
    }

    pub(crate) const fn set_tracking_headers(&mut self, tracking_headers: TrackingHeaders) {
        self.tracking_headers = Some(tracking_headers);
    }

    /// `$this instanceof RemoteTemplateTransportInterface`.
    pub const fn supports_remote_templates(&self) -> bool {
        self.remote_templates
    }

    /// `setRateLimiterFactory($rateLimiterFactory)`: the limiter of the
    /// messages that this transport sends. `send()` throws a
    /// `RateLimitExceededException` over the limit.
    #[cfg(feature = "rate-limiter")]
    pub fn set_rate_limiter_factory(
        &self,
        rate_limiter_factory: Arc<dyn RateLimiterFactoryInterface>,
    ) -> &Self {
        *self
            .rate_limiter_factory
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(rate_limiter_factory);
        self
    }

    /// Whether the transport has a rate limiter.
    #[cfg(feature = "rate-limiter")]
    pub fn has_rate_limiter_factory(&self) -> bool {
        self.rate_limiter_factory
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// `$this->rateLimiterFactory?->create()`, and what
    /// `consume(1)->ensureAccepted()` of the limiter gives.
    #[cfg_attr(
        not(feature = "rate-limiter"),
        expect(
            clippy::unnecessary_wraps,
            clippy::unused_self,
            reason = "the limiter is a build feature"
        )
    )]
    fn rate_limiter(&self) -> Result<impl FnOnce() -> Result<()> + use<>> {
        #[cfg(feature = "rate-limiter")]
        {
            let factory = self
                .rate_limiter_factory
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let limiter = factory
                .map(|factory| factory.create(None))
                .transpose()
                .map_err(Error::from_rate_limiter)?;
            Ok(move || match limiter {
                Some(limiter) => limiter
                    .consume(1)
                    .and_then(|limit| limit.ensure_accepted().map(|_| ()))
                    .map_err(Error::from_rate_limiter),
                None => Ok(()),
            })
        }
        #[cfg(not(feature = "rate-limiter"))]
        Ok(|| Ok(()))
    }

    /// `setMaxPerSecond()`: 0 (or less) is no limit.
    pub fn set_max_per_second(&self, rate: f64) {
        let mut throttle = self.throttle.lock().unwrap_or_else(PoisonError::into_inner);
        throttle.rate = if rate <= 0.0 { 0.0 } else { rate };
        throttle.last_sent = 0.0;
    }

    /// `getLogger()`.
    pub fn get_logger(&self) -> &Arc<dyn LoggerInterface> {
        &self.logger
    }

    /// The dispatcher.
    pub fn dispatcher(&self) -> Option<&Arc<dyn EventDispatcherInterface>> {
        self.dispatcher.as_ref()
    }

    fn dispatch(
        dispatcher: &Arc<dyn EventDispatcherInterface>,
        event: &mut dyn symfony_event_dispatcher_contracts::EventObject,
    ) -> Result<()> {
        dispatcher
            .dispatch(event, None)
            .map_err(Error::from_throwable)
    }

    /// `send($message, $envelope)` of the transport `name`, whose
    /// `doSend()` is `do_send`.
    ///
    /// # Errors
    ///
    /// What `Envelope::create()`, a listener, `new SentMessage()` and
    /// `doSend()` throw.
    pub fn send(
        &self,
        name: &str,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
        do_send: impl FnOnce(&mut SentMessage) -> Result<()>,
    ) -> Result<Option<SentMessage>> {
        self.send_as(name, self.class, message, envelope, do_send)
    }

    /// The same of the class `class` (`static::class`).
    ///
    /// # Errors
    ///
    /// The same.
    pub fn send_as(
        &self,
        name: &str,
        class: &str,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
        do_send: impl FnOnce(&mut SentMessage) -> Result<()>,
    ) -> Result<Option<SentMessage>> {
        let message = message.clone_message();
        let envelope = match envelope {
            Some(envelope) => envelope.clone_envelope(),
            None => EnvelopeRef::new(Envelope::create(&message)?),
        };
        let ensure_rate_limit = self.rate_limiter()?;
        let result = self.send_unthrottled(name, class, message, envelope, |sent_message| {
            ensure_rate_limit()?;
            do_send(sent_message)
        });
        self.check_throttling();
        result
    }

    /// `ensureRemoteTemplateSupport($message)`.
    fn ensure_remote_template_support(&self, class: &str, message: &SharedMessage) -> Result<()> {
        let has_template = matches!(
            &*message.lock(),
            AnyMessage::Email(email) if email.get_remote_template().is_some()
        );
        if has_template && !self.remote_templates {
            return Err(Error::logic(format!(
                "The \"{class}\" transport does not support sending emails rendered from a remote template."
            )));
        }
        Ok(())
    }

    /// `mapTracking($message)`: a copy whose `X-Track` header is replaced,
    /// so that the caller's message keeps it.
    fn map_tracking(&self, message: SharedMessage) -> Result<SharedMessage> {
        if message.with_headers(|headers| headers.has(TrackingHeader::NAME)) != Some(true) {
            return Ok(message);
        }
        let message = message.clone_message();
        if let Some(tracking_headers) = self.tracking_headers {
            message.with_headers_mut(tracking_headers).transpose()?;
        }
        Ok(message)
    }

    /// The `try` part of `send()`.
    fn send_unthrottled(
        &self,
        name: &str,
        class: &str,
        message: SharedMessage,
        envelope: EnvelopeRef,
        do_send: impl FnOnce(&mut SentMessage) -> Result<()>,
    ) -> Result<Option<SentMessage>> {
        let Some(dispatcher) = &self.dispatcher else {
            self.ensure_remote_template_support(class, &message)?;
            let message = self.map_tracking(message)?;
            let mut sent_message = SentMessage::new(&message, envelope)?;
            do_send(&mut sent_message)?;
            return Ok(Some(sent_message));
        };

        let mut event = MessageEvent::new(message, envelope, name, false);
        Self::dispatch(dispatcher, &mut event)?;
        if event.is_rejected() {
            return Ok(None);
        }
        let envelope = event.get_envelope().clone();
        let message = event.get_message().clone();

        if let Some(class) = unrendered_templated_email(&message) {
            return Err(Error::logic(format!(
                "You must configure a \"Symfony\\Component\\Mime\\BodyRendererInterface\" when a \"{class}\" instance has a text or HTML template set."
            )));
        }

        self.ensure_remote_template_support(class, &message)?;

        // after the listeners, as they can add the default tracking flags
        let message = self.map_tracking(message)?;
        let mut sent_message = SentMessage::new(&message, envelope)?;
        if let Err(error) = do_send(&mut sent_message) {
            let mut failed = FailedMessageEvent::new(message, error.clone());
            Self::dispatch(dispatcher, &mut failed)?;
            self.check_throttling();
            return Err(error);
        }
        let mut sent = SentMessageEvent::new(sent_message);
        Self::dispatch(dispatcher, &mut sent)?;
        Ok(Some(sent.get_message().clone()))
    }

    /// `checkThrottling()`.
    fn check_throttling(&self) {
        let mut throttle = self.throttle.lock().unwrap_or_else(PoisonError::into_inner);
        if throttle.rate == 0.0 {
            return;
        }
        let sleep = (1.0 / throttle.rate) - (clock_microtime() - throttle.last_sent);
        if sleep > 0.0 {
            self.logger.debug(
                &format!("Email transport \"{CLASS}\" sleeps for {sleep:.2} seconds"),
                Vec::new(),
            );
            clock_sleep(sleep);
        }
        throttle.last_sent = clock_microtime();
    }
}

/// `stringifyAddresses()`: `$address->toString()` of each address.
///
/// # Errors
///
/// What encoding an address throws.
pub fn stringify_addresses(addresses: &[Address]) -> Result<Vec<Vec<u8>>> {
    Ok(addresses
        .iter()
        .map(Address::to_string)
        .collect::<symfony_mime::Result<_>>()?)
}
