//! Upstream: symfony/notifier Tests/NotifierTest.php

use std::sync::Arc;

use php2rs_rustfony_notifier::channel::{Kind, MessageChannel};
use php2rs_rustfony_notifier::notifier::Channels;
use php2rs_rustfony_notifier::transport::NullTransport;
use php2rs_rustfony_notifier::{Notification, Notifier, NotifierInterface};

#[test]
fn testItThrowAnExplicitErrorIfAnSmsChannelDoesNotHaveRecipient() {
    let channel = MessageChannel::new(Kind::Sms, Some(Arc::new(NullTransport::new(None))), None)
        .expect("channel");
    let notifier = Notifier::new(
        Channels::Map(vec![("sms".to_owned(), Arc::new(channel))]),
        None,
    );

    let error = notifier
        .send(&Notification::shared("Hello World!", &["sms/twilio"]), &[])
        .expect_err("LogicException");

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
    assert_eq!("The \"sms\" channel needs a Recipient.", error.message());
}
