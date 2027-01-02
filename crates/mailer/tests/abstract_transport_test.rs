//! Upstream: symfony/mailer Tests/Transport/AbstractTransportTest.php
//!
//! testRenderedTemplatedEmail's `ArrayLoader` template is compiled ahead
//! of time (build.rs).

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its loaders as Rc"
)]

use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_mailer::event::FailedMessageEvent;
use php2rs_rustfony_mailer::event_listener::MessageListener;
use php2rs_rustfony_mailer::header::TrackingHeader;
use php2rs_rustfony_mailer::transport::{AbstractTransport, NullTransport, TransportInterface};
use php2rs_rustfony_mailer::{
    RemoteTemplateEmail, RemoteTemplateEmailExt, SentMessage, SharedMessage,
};
use symfony_clock::test::ClockSensitiveTrait;
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventSubscriber, Listener,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mime::header::{HeaderBody, Headers};
use symfony_mime::raw_message::RawMessage;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;
use symfony_rate_limiter::{RateLimit, RateLimiterFactory};
use symfony_twig_bridge::mime::{BodyRenderer, EnvironmentFn, TemplatedEmail, TemplatedEmailExt};
use twig::Environment;
use twig::loader::{ArrayLoader, CompiledLoader};

use crate::support::{
    CountingTransport, FakeTransport, NeverLimiter, email, envelope, rejecting_dispatcher,
};

/// `assertEqualsWithDelta($expected, $actual, 1)`.
fn assert_near(expected: f64, actual: f64) {
    assert!(
        (expected - actual).abs() <= 1.0,
        "{actual} is not {expected} (+/- 1)"
    );
}

#[test]
fn testThrottling() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let transport = NullTransport::new(None, None);
    transport.base().set_max_per_second(2.0 / 10.0);
    let message = SharedMessage::from(RawMessage::new(""));
    let envelope = envelope("fabien@example.com", "helene@example.com");
    // `$clock->now()->getTimestamp()`
    let time = || {
        php2rs_compatibility_tools::value::ops::to_float(&Value::Int(clock.now().get_timestamp()))
    };

    let start = time();
    for expected in [0.0, 5.0, 10.0, 15.0] {
        transport.send(&message, Some(&envelope)).expect("sent");
        assert_near(expected, time() - start);
    }

    let start = time();
    transport.base().set_max_per_second(-3.0);
    for _ in 0..2 {
        transport.send(&message, Some(&envelope)).expect("sent");
        assert_near(0.0, time() - start);
    }
}

#[test]
fn testRateLimiting() {
    let transport = CountingTransport::new(None);
    let config = php_array![
        "id" => "mailer",
        "policy" => "fixed_window",
        "limit" => 2i64,
        "interval" => "1 hour",
    ];
    let factory =
        RateLimiterFactory::new(&config, Arc::new(InMemoryStorage::new())).expect("a factory");
    transport.base.set_rate_limiter_factory(Arc::new(factory));

    let message = SharedMessage::from(RawMessage::new(""));
    let envelope = envelope("fabien@example.com", "helene@example.com");
    for _ in 0..2 {
        let sent = transport.send(&message, Some(&envelope)).expect("sent");
        assert!(sent.is_some());
    }

    let error = transport
        .send(&message, Some(&envelope))
        .expect_err("The third message should not have been sent.");
    assert!(error.is_a(RATE_LIMIT_EXCEEDED), "{error}");
    assert_eq!(2, transport.sent.load(Ordering::SeqCst));
}

const RATE_LIMIT_EXCEEDED: &str =
    "Symfony\\Component\\RateLimiter\\Exception\\RateLimitExceededException";

/// With a dispatcher, a message over the limit is a failed message: the
/// limit is read between the `MessageEvent` and `doSend()`.
#[test]
fn rate_limit_dispatches_a_failed_message_event() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let failures = Arc::new(Mutex::new(Vec::new()));
    let seen = failures.clone();
    dispatcher
        .add_listener(
            FailedMessageEvent::CLASS,
            Listener::closure(move |event, _, _| {
                let event = event
                    .downcast_mut::<FailedMessageEvent>()
                    .expect("a FailedMessageEvent");
                seen.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(event.get_error().is_a(RATE_LIMIT_EXCEEDED));
                Ok(())
            }),
            0,
        )
        .expect("listener");
    let transport = CountingTransport::new(Some(dispatcher));
    let retry_after = php2rs_compatibility_tools::date::DateTimeImmutable::new("+30 seconds", None)
        .expect("a date");
    transport
        .base
        .set_rate_limiter_factory(Arc::new(NeverLimiter::new(RateLimit::new(
            0,
            retry_after,
            false,
            2,
        ))));

    transport
        .send(
            &SharedMessage::from(RawMessage::new("")),
            Some(&envelope("fabien@example.com", "helene@example.com")),
        )
        .expect_err("over the limit");
    assert_eq!(
        vec![true],
        *failures.lock().unwrap_or_else(PoisonError::into_inner)
    );
    assert_eq!(0, transport.sent.load(Ordering::SeqCst));
}

/// The e-mail with the remote template `welcome`.
fn remote_template_email() -> SharedMessage {
    let mut email = RemoteTemplateEmail::create(None, None);
    email.from(["fabien@example.com"]).expect("from");
    email.to(["helene@example.com"]).expect("to");
    email
        .remote_template(Some("welcome"), php_array!["firstName" => "Fabien"])
        .expect("template");
    SharedMessage::from(email)
}

#[test]
fn testSendingRemoteTemplateEmailWithUnsupportedTransport() {
    let transport = CountingTransport::new(Some(Arc::new(EventDispatcher::new())));

    let error = transport
        .send(&remote_template_email(), None)
        .expect_err("not supported");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\LogicException"));
    assert!(
        error
            .message()
            .contains("does not support sending emails rendered from a remote template"),
        "{error}"
    );
}

#[test]
fn testSendingRemoteTemplateEmailWithSupportedTransport() {
    let transport = NullTransport::new(Some(Arc::new(EventDispatcher::new())), None);

    let sent = transport
        .send(&remote_template_email(), None)
        .expect("sent");
    assert!(sent.is_some());
}

#[test]
fn testSendingRawMessages() {
    let transport = NullTransport::new(None, None);
    let error = transport
        .send(
            &SharedMessage::from(RawMessage::new("Some raw email message")),
            None,
        )
        .expect_err("a raw message without an envelope");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\LogicException"));
}

/// The compiled template of testRenderedTemplatedEmail (build.rs).
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::absolute_paths,
    reason = "build.rs output (compiled Twig templates)"
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/templated_email_templates.rs"));
}

#[test]
fn testNotRenderedTemplatedEmail() {
    let dispatcher: Arc<dyn EventDispatcherInterface> = Arc::new(EventDispatcher::new());
    let transport = NullTransport::new(Some(dispatcher), None);
    let mut email = TemplatedEmail::create(None, None);
    email
        .html_template(Some("Some template"))
        .expect("a TemplatedEmail");

    let error = transport
        .send(&SharedMessage::new(email), None)
        .expect_err("a LogicException");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\LogicException"));
}

#[test]
fn testRenderedTemplatedEmail() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let contracts: Arc<dyn EventDispatcherInterface> = dispatcher.clone();
    let transport = NullTransport::new(Some(contracts), None);
    let twig = EnvironmentFn::new(|| {
        let environment = Environment::new(Vec::new())?;
        environment.set_loader(Rc::new(CompiledLoader::new(
            Rc::new(ArrayLoader::new([("tpl", "Some message")])),
            generated::TEMPLATES.iter().copied(),
        )));
        Ok(environment)
    });
    let renderer = Arc::new(BodyRenderer::new(
        twig,
        php2rs_compatibility_tools::value::PhpArray::new(),
        None,
        None,
    ));
    let listener = MessageListener::new(None, Some(renderer), &MessageListener::DEFAULT_RULES)
        .expect("listener");
    dispatcher
        .add_subscriber(Arc::new(listener) as Arc<dyn EventSubscriber>)
        .expect("subscriber");

    let mut email = TemplatedEmail::create(None, None);
    email.to(["me@example.com"]).expect("to");
    email.from(["me@example.com"]).expect("from");
    email.html_template(Some("tpl")).expect("a TemplatedEmail");
    let sent_message = transport
        .send(&SharedMessage::new(email), None)
        .expect("sent")
        .expect("not rejected");
    let text = String::from_utf8(
        sent_message
            .get_message()
            .lock()
            .to_string()
            .expect("string"),
    )
    .expect("UTF-8");
    assert!(text.contains("Some message"), "{text}");
}

#[test]
fn testRejectMessage() {
    let dispatcher = rejecting_dispatcher();
    let transport = FakeTransport {
        base: AbstractTransport::new(Some(dispatcher), None),
    };
    let message = SharedMessage::from(RawMessage::new(""));
    let envelope = envelope("fabien@example.com", "helene@example.com");
    assert!(
        transport
            .send(&message, Some(&envelope))
            .expect("no error")
            .is_none()
    );
}

/// `addTrackingHeaders()` of the anonymous transport.
fn add_tracking_headers(headers: &mut Headers) -> symfony_mime::Result<()> {
    let tracking = TrackingHeader::from_headers(headers).unwrap_or_default();
    let flag = |flag: Option<bool>| flag.map_or_else(|| "null".to_owned(), |flag| flag.to_string());
    headers.add_text_header(
        "X-Provider-Track",
        format!(
            "[{},{}]",
            flag(tracking.get_opens()),
            flag(tracking.get_clicks())
        ),
    )?;
    headers.remove(TrackingHeader::NAME);
    Ok(())
}

#[test]
fn testTrackingFlagsAddedByAListener() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let mut defaults = Headers::default();
    defaults
        .add(TrackingHeader::create(Some(false), Some(false)).expect("a header"))
        .expect("added");
    let listener = MessageListener::new(Some(defaults), None, &MessageListener::DEFAULT_RULES)
        .expect("a listener");
    dispatcher
        .add_subscriber(Arc::new(listener))
        .expect("subscribed");
    let mut transport = CountingTransport::new(Some(dispatcher));
    transport.base = transport.base.with_tracking_headers(add_tracking_headers);

    let message = SharedMessage::from(email("fabien@example.com", "helene@example.com", "Hello"));
    let provider_track = |sent: &SentMessage| {
        sent.get_original_message()
            .with_headers(|headers| headers.get_header_body("X-Provider-Track"))
            .flatten()
    };
    let sent = transport
        .send(&message, None)
        .expect("sent")
        .expect("a message");
    assert!(
        matches!(provider_track(&sent), Some(HeaderBody::Text(text)) if text == b"[false,false]")
    );
    let text = sent.get_message().lock().to_string().expect("the message");
    assert!(!String::from_utf8_lossy(&text).contains(TrackingHeader::NAME));

    message
        .with_headers_mut(|headers| {
            headers
                .add(TrackingHeader::create(Some(true), None).expect("a header"))
                .map(|_| ())
        })
        .expect("headers")
        .expect("added");
    let sent = transport
        .send(&message, None)
        .expect("sent")
        .expect("a message");
    assert!(
        matches!(provider_track(&sent), Some(HeaderBody::Text(text)) if text == b"[true,null]")
    );
    assert_eq!(
        Some(true),
        message.with_headers(|headers| headers.has(TrackingHeader::NAME))
    );
}
