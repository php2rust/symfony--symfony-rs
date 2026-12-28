//! Upstream: symfony/mailer Tests/EventListener/SmimeSignedMessageListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::SmimeSignedMessageListener;
use symfony_mime::crypto::SMimeSigner;

use crate::event_listener::signing_support::{body_class, fixture, message};
use crate::support::envelope;

#[test]
fn testSmimeMessageSigningProcess() {
    let signer = SMimeSigner::new(&fixture("sign.crt"), &fixture("sign.key"), None, None, None)
        .expect("signer");
    let listener = SmimeSignedMessageListener::new(Arc::new(signer));
    let message = message(false);
    let mut event = MessageEvent::new(
        message.clone(),
        envelope("sender@example.com", "r1@example.com"),
        "default",
        false,
    );

    listener.on_message(&mut event).expect("signed");
    assert!(!message.same(event.get_message()));
    assert_eq!(
        "Symfony\\Component\\Mime\\Part\\TextPart",
        body_class(&message)
    );
    assert_eq!(
        "Symfony\\Component\\Mime\\Part\\SMimePart",
        body_class(event.get_message())
    );
}
