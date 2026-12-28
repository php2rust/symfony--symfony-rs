//! Upstream: symfony/mailer Tests/EventListener/PgpMimeSignAndEncryptListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::{
    InMemoryPgpPublicKeyRepository, OnMissingKey, PgpMimeEncryptedMessageListener,
    PgpMimeSignedMessageListener,
};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mime::crypto::{PgpEncrypter, PgpOptions};

use crate::event_listener::signing_support::{
    body_class, envelope_to, has_header, message_with, pgp_key, pgp_signer, skipped_without_gpg,
};

#[test]
fn testMessageIsSignedBeforeBeingEncrypted() {
    if skipped_without_gpg() {
        return;
    }
    let repository = InMemoryPgpPublicKeyRepository::new([("pgp@pulli.dev", pgp_key("public"))]);
    let encrypter = Arc::new(PgpEncrypter::new(PgpOptions::default()));

    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_subscriber(Arc::new(PgpMimeEncryptedMessageListener::new(
            Arc::new(repository),
            PgpMimeEncryptedMessageListener::encrypter(encrypter),
            OnMissingKey::default(),
            false,
            None,
        )))
        .expect("subscriber");
    dispatcher
        .add_subscriber(Arc::new(PgpMimeSignedMessageListener::with_signer(
            Arc::new(pgp_signer()),
        )))
        .expect("subscriber");

    let message = message_with(
        "pgp@pulli.dev",
        &[("X-Pgp-Sign", "true"), ("X-Pgp-Encrypt", "true")],
    );
    let mut event = MessageEvent::new(
        message,
        envelope_to("pgp@pulli.dev", &["pgp@pulli.dev"]),
        "default",
        false,
    );

    dispatcher.dispatch(&mut event, None).expect("dispatched");

    assert_eq!(
        "Symfony\\Component\\Mime\\Part\\Multipart\\PgpEncryptedPart",
        body_class(event.get_message())
    );
    assert!(!has_header(event.get_message(), "X-Pgp-Sign"));
    assert!(!has_header(event.get_message(), "X-Pgp-Encrypt"));
}
