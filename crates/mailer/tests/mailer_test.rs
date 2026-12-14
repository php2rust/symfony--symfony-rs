//! Upstream: symfony/mailer Tests/MailerTest.php
//!
//! testSendingRawMessages and testSendMessageToBus need the message bus
//! (symfony/messenger): not ported yet.

use std::sync::Arc;

use symfony_mailer::transport::AbstractTransport;
use symfony_mailer::{Mailer, MailerInterface, SharedMessage};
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
