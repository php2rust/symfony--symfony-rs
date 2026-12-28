//! Upstream: symfony/mailer Tests/SentMessageTest.php

use php2rs_rustfony_mailer::{SentMessage, SharedMessage};
use symfony_mime::raw_message::RawMessage;

use crate::support::{email, envelope};

#[test]
fn test() {
    let r = SharedMessage::from(RawMessage::new("Email"));
    let e = envelope("fabien@example.com", "helene@example.com");
    let m = SentMessage::new(&r, e.clone()).expect("sent message");
    assert!(r.same(m.get_original_message()));
    assert!(r.same(m.get_message()));
    assert!(e.same(m.get_envelope()));
    // one lock at a time: the sent message holds the same message
    let string = r.lock().to_string().expect("string");
    assert_eq!(string, m.to_string().expect("string"));
    let chunks = r.lock().to_iterable().expect("chunks");
    assert_eq!(chunks, m.to_iterable().expect("chunks"));

    let r = SharedMessage::from(email("fabien@example.com", "helene@example.com", "text"));
    let m = SentMessage::new(&r, e).expect("sent message");
    assert!(r.same(m.get_original_message()));
    assert!(!r.same(m.get_message()));
}

#[test]
fn testMessageIdOfARawMessageWithoutTransportId() {
    let m = SentMessage::new(
        &SharedMessage::from(RawMessage::new("Email")),
        envelope("fabien@example.com", "helene@example.com"),
    )
    .expect("sent message");

    assert_eq!("", m.get_message_id());
}
