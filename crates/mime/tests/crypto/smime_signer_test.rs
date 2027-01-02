//! SMimeSignerTest.php at symfony/mime v8.2.3. The signature is checked
//! as `openssl_pkcs7_verify()` does (see
//! `smime_test_case.rs`).
//!
//! Upstream: symfony/mime Tests/Crypto/SMimeSignerTest.php

use php2rs_rustfony_mime::crypto::smime_signer::PKCS7_DETACHED;
use php2rs_rustfony_mime::crypto::{MessageRef, SMimeEncrypter, SMimeSigner};
use php2rs_rustfony_mime::header::Headers;
use php2rs_rustfony_mime::part::{DataPart, Part, TextPart};
use php2rs_rustfony_mime::serialization::{serialize_message, unserialize_message};
use php2rs_rustfony_mime::stream::Stream;
use php2rs_rustfony_mime::{AnyMessage, Email, Message};

use super::smime_test_case::{
    add_message_id, assert_message_headers, date, pkcs7_verify, sample, testing_email,
};
use crate::common::fixtures;

/// `new Message((new Headers())->addDateHeader(...)->addMailboxListHeader('From', ...), new TextPart('content'))`.
fn content_message() -> Message {
    let mut headers = Headers::default();
    headers
        .add_date_header("Date", date())
        .unwrap()
        .add_mailbox_list_header("From", ["fabien@symfony.com"])
        .unwrap();
    Message::new(
        Some(headers),
        Some(Part::Text(TextPart::plain("content").unwrap())),
    )
}

fn signer() -> SMimeSigner {
    SMimeSigner::new(&sample("sign.crt"), &sample("sign.key"), None, None, None).unwrap()
}

/// `assertMessageSignatureIsValid()`.
fn assert_message_signature_is_valid<'a>(message: &Message, original: impl Into<MessageRef<'a>>) {
    let message_string = message.to_string().unwrap();
    assert_message_headers(message, original);
    assert!(
        pkcs7_verify(&message_string),
        "Verification of the message failed."
    );

    if !message_string.windows(14).any(|w| w == b"enveloped-data") {
        // Tamper to ensure it actually verified
        let tampered = String::from_utf8_lossy(&message_string).replace(
            "Content-Transfer-Encoding: ",
            "Content-Transfer-Encoding:  ",
        );
        assert!(
            !pkcs7_verify(tampered.as_bytes()),
            "Verification of the message failed."
        );
    }
}

#[test]
fn testSignedMessage() {
    let message = content_message();
    let signed_message = signer().sign(&message).unwrap();
    assert_message_signature_is_valid(&signed_message, &message);
}

#[test]
fn testSignedMessageDoesNotSplitCrlfAcrossChunks() {
    // The signed output is read back in 16372-byte chunks.
    // Shifting the body by up to one line length makes a CRLF straddle a chunk boundary for at least one shift.
    let signer = signer();
    let lines: Vec<String> = (0..1000)
        .map(|i| format!("{:.<60}", format!("Line {i}")))
        .collect();
    let lines = lines.join("\r\n");
    for shift in 0..62 {
        let mut headers = Headers::default();
        headers
            .add_mailbox_list_header("From", ["fabien@symfony.com"])
            .unwrap();
        let body = format!("{}\r\n{lines}", "x".repeat(shift));
        let message = Message::new(
            Some(headers),
            Some(Part::Text(TextPart::plain(body.as_str()).unwrap())),
        );

        let output = signer.sign(&message).unwrap().to_string().unwrap();
        assert!(!output.windows(3).any(|w| w == b"\r\r\n"), "shift {shift}");
    }
}

#[test]
fn testSignEncryptedMessage() {
    let mut message = testing_email("fabien@symfony.com");
    add_message_id(&mut message, "some@id");

    let encrypter = SMimeEncrypter::new(&sample("encrypt.crt"), None).unwrap();
    let encrypted_message = encrypter.encrypt(&message).unwrap();

    let signed_message = signer().sign(&encrypted_message).unwrap();
    assert_message_signature_is_valid(&signed_message, &message);
}

#[test]
fn testSignedMessageWithPassphrase() {
    let message = content_message();
    let signer = SMimeSigner::new(
        &sample("sign3.crt"),
        &sample("sign3.key"),
        Some("symfony-rocks"),
        None,
        None,
    )
    .unwrap();
    let signed_message = signer.sign(&message).unwrap();
    assert_message_signature_is_valid(&signed_message, &message);
}

#[test]
fn testProperSerialiable() {
    let mut message = testing_email("fabien@symfony.com");
    add_message_id(&mut message, "some@id");

    let signed_message = signer().sign(&message).unwrap();

    let mut any = AnyMessage::from(signed_message.clone());
    let restored = unserialize_message(&serialize_message(&mut any).unwrap())
        .unwrap()
        .unwrap();
    let AnyMessage::Message(restored_message) = &restored else {
        panic!("a Message");
    };

    assert_eq!(
        signed_message.to_iterable().unwrap().concat(),
        restored.to_iterable().unwrap().concat()
    );
    assert_eq!(
        signed_message.to_string().unwrap(),
        restored.to_string().unwrap()
    );
    assert_message_signature_is_valid(restored_message, &message);
}

#[test]
fn testSignedMessageWithBcc() {
    let mut message = Email::default();
    message
        .date(date())
        .unwrap()
        .to(["fabien@symfony.com"])
        .unwrap()
        .add_bcc(["fabien@symfony.com", "s.stok@rollerscapes.net"])
        .unwrap()
        .subject("I am your sign of fear")
        .unwrap()
        .from(["noreply@example.com"])
        .unwrap()
        .text(Some("El Barto was not here".into()), "utf-8")
        .unwrap();

    let signed_message = signer().sign(&message).unwrap();
    assert_message_signature_is_valid(&signed_message, &message);
}

#[test]
fn testSignedMessageWithAttachments() {
    let mut headers = Headers::default();
    headers
        .add_date_header("Date", date())
        .unwrap()
        .add_mailbox_list_header("From", ["fabien@symfony.com"])
        .unwrap()
        .add_mailbox_list_header("To", ["fabien@symfony.com"])
        .unwrap();
    let mut message = Email::new(Some(headers), None);
    message
        .html(
            Some("html content <img src=\"cid:test.gif\">".into()),
            "utf-8",
        )
        .unwrap();
    message.text(Some("text content".into()), "utf-8").unwrap();
    let fopen = |name: &str| {
        Stream::seekable(std::fs::File::open(format!("{}/mimetypes/{name}", fixtures())).unwrap())
    };
    message.add_part(DataPart::new(fopen("test"), None, None, None).unwrap());
    message.add_part(
        DataPart::new(fopen("test.gif"), Some(b"test.gif".as_slice()), None, None).unwrap(),
    );

    let signed_message = signer().sign(&message).unwrap();
    assert_message_signature_is_valid(&signed_message, &message);
}

#[test]
fn testSignedMessageExtraCerts() {
    let message = content_message();
    let signer = SMimeSigner::new(
        &sample("sign.crt"),
        &sample("sign.key"),
        None,
        Some(&sample("intermediate.crt")),
        Some(PKCS7_DETACHED),
    )
    .unwrap();
    let signed_message = signer.sign(&message).unwrap();
    assert_message_signature_is_valid(&signed_message, &message);
}

#[test]
fn testSignedMessageCanBeSentMoreThanOnce() {
    let signed_message = signer().sign(&content_message()).unwrap();

    let first = signed_message.clone();
    let second = signed_message;

    assert_eq!(
        first.get_body().unwrap().to_iterable().unwrap().concat(),
        second.get_body().unwrap().to_string().unwrap()
    );
}
