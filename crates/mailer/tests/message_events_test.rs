//! Upstream: symfony/mailer Tests/Event/MessageEventsTest.php

use std::sync::Arc;

use php2rs_rustfony_mailer::event::{MessageEvent, MessageEvents};
use php2rs_rustfony_mailer::event_listener::MessageLoggerListener;
use php2rs_rustfony_mailer::messenger::{MessageHandler, SendEmailMessage};
use php2rs_rustfony_mailer::transport::{NullTransport, SharedTransport, Transports};
use php2rs_rustfony_mailer::{Mailer, MailerInterface};
use symfony_event_dispatcher::{
    EventDispatcher, EventDispatcherInterface as _, EventSubscriber, Listener,
};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_messenger::handler::HandlersLocator;
use symfony_messenger::middleware::HandleMessageMiddleware;
use symfony_messenger::{MessageBus, MessageBusInterface};

use crate::messenger_support::{email_with_subject, subject_of, text_header};

fn transports(dispatcher: &Arc<EventDispatcher>) -> SharedTransport {
    let contracts: Arc<dyn EventDispatcherInterface> = dispatcher.clone();
    let null: SharedTransport = Arc::new(NullTransport::new(Some(contracts), None));
    Arc::new(Transports::new([("main".to_owned(), null)]).expect("transports"))
}

fn send_two_emails(
    dispatcher: &Arc<EventDispatcher>,
    logger: &Arc<MessageLoggerListener>,
    transports: SharedTransport,
    bus: Arc<dyn MessageBusInterface>,
) -> MessageEvents {
    dispatcher
        .add_subscriber(logger.clone() as Arc<dyn EventSubscriber>)
        .expect("subscriber");
    dispatcher
        .add_listener(
            MessageEvent::CLASS,
            Listener::closure(|event, _, _| {
                let event = event
                    .downcast_mut::<MessageEvent>()
                    .expect("a MessageEvent");
                let status = if event.is_queued() { "queued" } else { "sent" };
                event
                    .get_message()
                    .with_headers_mut(|headers| {
                        headers.add_text_header("X-Status", status).map(|_| ())
                    })
                    .expect("a message has headers")?;
                Ok(())
            }),
            0,
        )
        .expect("listener");
    let mailer = Mailer::with_bus(transports, Some(bus), Some(dispatcher.clone()));
    mailer
        .send(&email_with_subject("First"), None)
        .expect("sent");
    mailer
        .send(&email_with_subject("Second"), None)
        .expect("sent");
    logger.get_events()
}

#[test]
fn testMessageSentThroughASynchronousBusIsReportedOnce() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let logger = Arc::new(MessageLoggerListener::new(None));
    let transports = transports(&dispatcher);
    let handler = MessageHandler::new(transports.clone());
    let locator = HandlersLocator::new(vec![(
        SendEmailMessage::CLASS.to_owned(),
        vec![handler.descriptor()],
    )]);
    let bus = Arc::new(MessageBus::new(vec![Arc::new(
        HandleMessageMiddleware::new(Arc::new(locator), false, None),
    )]));
    let events = send_two_emails(&dispatcher, &logger, transports, bus);

    assert_eq!(4, events.get_events(None).len());
    let messages = events.get_messages(None);
    assert_eq!(2, messages.len());
    assert_eq!("First", subject_of(&messages[0]));
    assert_eq!("Second", subject_of(&messages[1]));
    assert_eq!(
        Some("sent".to_owned()),
        text_header(&messages[0], "X-Status")
    );
    assert_eq!(
        Some("sent".to_owned()),
        text_header(&messages[1], "X-Status")
    );
}

#[test]
fn testMessageLeftInTheQueueIsStillReported() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let logger = Arc::new(MessageLoggerListener::new(None));
    let transports = transports(&dispatcher);
    let events = send_two_emails(
        &dispatcher,
        &logger,
        transports,
        Arc::new(MessageBus::default()),
    );

    assert_eq!(2, events.get_events(None).len());
    let messages = events.get_messages(None);
    assert_eq!(2, messages.len());
    assert_eq!("First", subject_of(&messages[0]));
    assert_eq!("Second", subject_of(&messages[1]));
    assert_eq!(
        Some("queued".to_owned()),
        text_header(&messages[0], "X-Status")
    );
    assert_eq!(
        Some("queued".to_owned()),
        text_header(&messages[1], "X-Status")
    );
}

#[test]
fn testQueuedMessageIsKeptWhenAnEmailWasSentBefore() {
    let dispatcher = Arc::new(EventDispatcher::new());
    let logger = Arc::new(MessageLoggerListener::new(None));
    dispatcher
        .add_subscriber(logger.clone() as Arc<dyn EventSubscriber>)
        .expect("subscriber");
    let transports = transports(&dispatcher);

    let mailer = Mailer::with_bus(transports.clone(), None, Some(dispatcher.clone()));
    mailer
        .send(&email_with_subject("Sent"), None)
        .expect("sent");
    let mailer = Mailer::with_bus(
        transports,
        Some(Arc::new(MessageBus::default())),
        Some(dispatcher.clone()),
    );
    mailer
        .send(&email_with_subject("Queued"), None)
        .expect("queued");

    let messages = logger.get_events().get_messages(None);
    assert_eq!(2, messages.len());
    assert_eq!("Sent", subject_of(&messages[0]));
    assert_eq!("Queued", subject_of(&messages[1]));
}
