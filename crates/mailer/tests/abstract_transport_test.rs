//! Upstream: symfony/mailer Tests/Transport/AbstractTransportTest.php
//!
//! testRenderedTemplatedEmail's `ArrayLoader` template is compiled ahead
//! of time (build.rs).

#![expect(
    clippy::disallowed_types,
    reason = "twig's Environment takes its loaders as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, EventSubscriber};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mailer::SharedMessage;
use symfony_mailer::event_listener::MessageListener;
use symfony_mailer::transport::{AbstractTransport, NullTransport, TransportInterface};
use symfony_mime::raw_message::RawMessage;
use symfony_twig_bridge::mime::{BodyRenderer, EnvironmentFn, TemplatedEmail, TemplatedEmailExt};
use twig::Environment;
use twig::loader::{ArrayLoader, CompiledLoader};

use crate::support::{FakeTransport, envelope, rejecting_dispatcher};

/// `time() - $start`.
fn elapsed(start: Instant) -> f64 {
    start.elapsed().as_secs_f64()
}

/// `assertEqualsWithDelta($expected, $actual, 1)`.
fn assert_near(expected: f64, actual: f64) {
    assert!(
        (expected - actual).abs() <= 1.0,
        "{actual} is not {expected} (+/- 1)"
    );
}

#[test]
fn testThrottling() {
    let transport = NullTransport::new(None, None);
    transport.base().set_max_per_second(2.0 / 10.0);
    let message = SharedMessage::from(RawMessage::new(""));
    let envelope = envelope("fabien@example.com", "helene@example.com");

    let start = Instant::now();
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(0.0, elapsed(start));
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(5.0, elapsed(start));
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(10.0, elapsed(start));
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(15.0, elapsed(start));

    let start = Instant::now();
    transport.base().set_max_per_second(-3.0);
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(0.0, elapsed(start));
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(0.0, elapsed(start));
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
        php_value::PhpArray::new(),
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
