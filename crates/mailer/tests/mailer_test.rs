//! Upstream: symfony/mailer Tests/MailerTest.php
//!
//! testSendingRawMessages and testSendMessageToBus use the message bus
//! (feature `messenger`).

use std::sync::Arc;

use php2rs_rustfony_mailer::transport::AbstractTransport;
use php2rs_rustfony_mailer::{Mailer, MailerInterface, SharedMessage};
use symfony_mime::raw_message::RawMessage;

use crate::support::{FakeTransport, envelope, rejecting_dispatcher};

#[test]
fn testRejectMessage() {
    let transport = FakeTransport {
        base: AbstractTransport::new(Some(rejecting_dispatcher()), None),
    };
    let mailer = Mailer::new(Arc::new(transport));
    let message = SharedMessage::from(RawMessage::new(""));
    let envelope = envelope("fabien@example.com", "helene@example.com");
    mailer
        .send(&message, Some(&envelope))
        .expect("the message is rejected, not sent");
}

/// `new DummyTransport('localhost')` of upstream's `TransportTest`: never
/// sends.
#[cfg(feature = "messenger")]
struct DummyTransport;

#[cfg(feature = "messenger")]
impl std::fmt::Display for DummyTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("dummy://local")
    }
}

#[cfg(feature = "messenger")]
impl php2rs_rustfony_mailer::transport::TransportInterface for DummyTransport {
    fn send(
        &self,
        _: &SharedMessage,
        _: Option<&php2rs_rustfony_mailer::EnvelopeRef>,
    ) -> php2rs_rustfony_mailer::Result<Option<php2rs_rustfony_mailer::SentMessage>> {
        panic!("This method newer should be called.")
    }
}

#[cfg(feature = "messenger")]
#[test]
fn testSendingRawMessages() {
    use symfony_event_dispatcher::EventDispatcher;
    use symfony_messenger::MessageBus;

    let mailer = Mailer::with_bus(
        Arc::new(DummyTransport),
        Some(Arc::new(MessageBus::default())),
        Some(Arc::new(EventDispatcher::new())),
    );
    let error = mailer
        .send(
            &SharedMessage::from(RawMessage::new("Some raw email message")),
            None,
        )
        .expect_err("a raw message without an envelope");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\LogicException"));
}

#[cfg(feature = "messenger")]
#[test]
fn testSendMessageToBus() {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject};
    use php2rs_rustfony_mailer::event::MessageEvent;
    use php2rs_rustfony_mailer::messenger::SendEmailMessage;
    use php2rs_rustfony_mailer::transport::NullTransport;
    use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};
    use symfony_messenger::stamp::{Stamp, StampInterface};
    use symfony_messenger::{Envelope, MessageBusInterface};
    use symfony_mime::Email;
    use symfony_mime::part::Body;

    use crate::messenger_support::subject_of;

    /// The anonymous bus: records the messages and the last stamps.
    #[derive(Default)]
    struct Bus {
        messages: Mutex<Vec<Object>>,
        stamps: Mutex<Vec<Stamp>>,
    }

    impl MessageBusInterface for Bus {
        fn dispatch(
            &self,
            message: Object,
            stamps: Vec<Stamp>,
        ) -> symfony_messenger::exception::Result<Envelope> {
            self.messages.lock().expect("lock").push(message.clone());
            *self.stamps.lock().expect("lock") = stamps.clone();
            Ok(Envelope::new(message, stamps))
        }
    }

    /// The anonymous stamp.
    #[derive(Debug)]
    struct AnonymousStamp;

    impl PhpObject for AnonymousStamp {
        fn class(&self) -> &'static str {
            "StampInterface@anonymous"
        }

        fn properties(&self) -> PhpArray {
            PhpArray::new()
        }
    }

    impl StampInterface for AnonymousStamp {}

    /// The mocked dispatcher: called once, with a `MessageEvent` whose
    /// subject is checked; it adds the stamp.
    struct Dispatcher {
        stamp: Stamp,
        calls: AtomicUsize,
    }

    impl EventDispatcherInterface for Dispatcher {
        fn dispatch(&self, event: &mut dyn EventObject, _: Option<&str>) -> Result<(), Throwable> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let event = event
                .downcast_mut::<MessageEvent>()
                .expect("a MessageEvent");
            event.add_stamp(self.stamp.clone())?;
            assert_eq!("Time for Symfony Mailer!", subject_of(event.get_message()));
            Ok(())
        }
    }

    let bus = Arc::new(Bus::default());
    let stamp: Stamp = Arc::new(AnonymousStamp);
    let dispatcher = Arc::new(Dispatcher {
        stamp: stamp.clone(),
        calls: AtomicUsize::new(0),
    });
    let mailer = Mailer::with_bus(
        Arc::new(NullTransport::new(Some(dispatcher.clone()), None)),
        Some(bus.clone()),
        Some(dispatcher.clone()),
    );
    let mut email = Email::new(None, None);
    email.from(["hello@example.com"]).expect("from");
    email.to(["you@example.com"]).expect("to");
    email.subject("Time for Symfony Mailer!").expect("subject");
    email
        .text(Some(Body::from("Sending emails is fun again!")), "utf-8")
        .expect("text");
    email
        .html(
            Some(Body::from(
                "<p>See Twig integration for better HTML integration!</p>",
            )),
            "utf-8",
        )
        .expect("html");
    let email = SharedMessage::from(email);
    mailer.send(&email, None).expect("dispatched");

    assert_eq!(1, dispatcher.calls.load(Ordering::SeqCst));
    let messages = bus.messages.lock().expect("lock");
    assert_eq!(1, messages.len());
    let sent = messages[0]
        .downcast_ref::<SendEmailMessage>()
        .expect("a SendEmailMessage");
    assert!(email.same(sent.get_message()));
    let stamps = bus.stamps.lock().expect("lock");
    assert_eq!(1, stamps.len());
    assert!(Arc::ptr_eq(&stamp, &stamps[0]));
}
