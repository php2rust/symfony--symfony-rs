//! MessagePartTest.php at symfony/mime v8.2.2. testSerialize uses
//! `php2rs_rustfony_mime::serialization`.
//!
//! Upstream: symfony/mime Tests/Part/MessagePartTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_rustfony_mime::Email;
use php2rs_rustfony_mime::part::{MessagePart, Part};
use php2rs_rustfony_mime::serialization::{serialize_part, unserialize_part};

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

#[test]
fn testSerialize() {
    let mut email = Email::new(None, None);
    email
        .date(DateTimeImmutable::new("now", None).unwrap())
        .unwrap()
        .from(["fabien@symfony.com"])
        .unwrap()
        .to(["you@example.com"])
        .unwrap()
        .text(Some("content".into()), "utf-8")
        .unwrap();
    let id = email.generate_message_id().unwrap();
    email
        .get_headers_mut()
        .add_id_header("Message-ID", [id])
        .unwrap();

    let p = MessagePart::new(email).unwrap();
    let expected = p.clone();
    let n = unserialize_part(&serialize_part(&mut Part::Message(p)).unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(expected.to_string().unwrap(), n.to_string().unwrap());
}
