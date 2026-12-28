//! Upstream: symfony/mailer Tests/EventListener/EnvelopeListenerTest.php

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::EnvelopeListener;
use php2rs_rustfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use rstest::rstest;
use symfony_mime::address::AddressArg;
use symfony_mime::raw_message::RawMessage;

use crate::support::address;

#[rstest]
#[case::no_recipients(&["r1@example.com", "r2@symfony.com"], None, &[])]
#[case::forced(&["admin@admin.com"], Some(&["admin@admin.com"][..]), &[])]
#[case::one_allowed(&["admin@admin.com", "r1@example.com"], Some(&["admin@admin.com"][..]), &[".*@example\\.com"])]
#[case::two_allowed(
    &["admin@admin.com", "r1@example.com", "r2@symfony.com"],
    Some(&["admin@admin.com"][..]),
    &[".*@example\\.com", ".*@symfony\\.com"]
)]
#[case::dedup(
    &["r1@example.com", "r2@symfony.com"],
    Some(&["r1@example.com"][..]),
    &[".*@example\\.com", ".*@symfony\\.com"]
)]
fn testRecipients(
    #[case] expected: &[&str],
    #[case] recipients: Option<&[&str]>,
    #[case] allowed_recipients: &[&str],
) {
    let listener = EnvelopeListener::new(
        None::<AddressArg>,
        recipients.map(<[&str]>::to_vec),
        allowed_recipients.iter().map(|r| (*r).to_owned()).collect(),
    )
    .expect("listener");
    let message = SharedMessage::from(RawMessage::new("message"));
    let envelope = EnvelopeRef::new(
        Envelope::new(
            address("sender@example.com"),
            vec![address("r1@example.com"), address("r2@symfony.com")],
        )
        .expect("envelope"),
    );
    let mut event = MessageEvent::new(message, envelope, "default", false);
    listener.on_message(&mut event).expect("listener");
    let recipients: Vec<String> = event
        .get_envelope()
        .lock()
        .get_recipients()
        .iter()
        .map(|a| String::from_utf8_lossy(a.get_address()).into_owned())
        .collect();
    assert_eq!(expected, recipients);
}
