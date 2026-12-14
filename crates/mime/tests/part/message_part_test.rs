//! MessagePartTest.php at symfony/mime v8.1.10. testSerialize waits for
//! PHP `serialize()` of parts.
//!
//! Upstream: symfony/mime Tests/Part/MessagePartTest.php

use symfony_mime::Email;
use symfony_mime::part::MessagePart;

use super::{headers, join, parameterized, unstructured};

#[test]
fn testConstructor() {
    let mut email = Email::default();
    email
        .from(["fabien@symfony.com"])
        .unwrap()
        .to(["you@example.com"])
        .unwrap()
        .text(Some("content".into()), "utf-8")
        .unwrap();
    let p = MessagePart::new(email).unwrap();
    let contains = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap().contains("content");
    assert!(contains(p.get_body().unwrap()));
    assert!(contains(p.body_to_string().unwrap()));
    assert!(contains(join(p.body_to_iterable().unwrap())));
    assert_eq!("message", p.get_media_type());
    assert_eq!("rfc822", p.get_media_subtype());
}

#[test]
fn testHeaders() {
    let mut email = Email::default();
    email
        .from(["fabien@symfony.com"])
        .unwrap()
        .text(Some("content".into()), "utf-8")
        .unwrap()
        .subject("Subject")
        .unwrap();
    let p = MessagePart::new(email).unwrap();
    assert_eq!(
        headers(vec![
            parameterized("Content-Type", "message/rfc822", &[("name", "Subject.eml")]),
            unstructured("Content-Transfer-Encoding", "base64"),
            parameterized(
                "Content-Disposition",
                "attachment",
                &[("name", "Subject.eml"), ("filename", "Subject.eml")]
            ),
        ]),
        p.get_prepared_headers().unwrap()
    );
}
