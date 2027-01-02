//! SMimeEncrypterTest.php at symfony/mime v8.2.3. The message is
//! decrypted as `openssl_pkcs7_decrypt()` does (see
//! `smime_test_case.rs`).
//!
//! Upstream: symfony/mime Tests/Crypto/SMimeEncrypterTest.php

use php2rs_rustfony_mime::crypto::{MessageRef, SMimeEncrypter, SMimeSigner};
use php2rs_rustfony_mime::{Email, Message};

use super::smime_test_case::{
    add_message_id, assert_message_headers, pkcs7_decrypt, sample, testing_email, without_cr,
};

/// `assertMessageIsEncryptedProperly()`.
fn assert_message_is_encrypted_properly<'a>(
    message: &Message,
    original: impl Into<MessageRef<'a>>,
) {
    let original = original.into();
    let message_string = message.to_string().unwrap();

    // Ensure the proper line-ending is used for compatibility with the RFC
    assert!(message_string.windows(2).any(|w| w == b"\n\r"));
    assert!(!message_string.windows(2).any(|w| w == b"\n\n"));

    assert_message_headers(message, original);
    let output = pkcs7_decrypt(&message_string);
    assert!(output.is_some(), "Decryption of the message failed.");

    let original_string = match original {
        MessageRef::Message(m) => m.to_string(),
        MessageRef::Email(e) => e.to_string(),
    }
    .unwrap();
    assert_eq!(
        without_cr(&original_string),
        without_cr(&output.unwrap_or_default())
    );
}

#[test]
fn testEncryptMessage() {
    let mut message = testing_email("fabien@symfony.com");
    add_message_id(&mut message, "some@id");

    let encrypter = SMimeEncrypter::new(&sample("encrypt.crt"), None).unwrap();
    let encrypted_message = encrypter.encrypt(&message).unwrap();

    assert_message_is_encrypted_properly(&encrypted_message, &message);
}

#[test]
fn testEncryptSignedMessage() {
    let mut message = testing_email("fabien@symfony.com");
    message.bcc(["luna@symfony.com"]).unwrap();
    add_message_id(&mut message, "some@id");

    let signer =
        SMimeSigner::new(&sample("sign.crt"), &sample("sign.key"), None, None, None).unwrap();
    let signed_message = signer.sign(&message).unwrap();

    let encrypter = SMimeEncrypter::new(&sample("encrypt.crt"), None).unwrap();
    let encrypted_message = encrypter.encrypt(&signed_message).unwrap();

    assert_message_is_encrypted_properly(&encrypted_message, &signed_message);
}

#[test]
fn testEncryptMessageWithMultipleCerts() {
    let mut message = testing_email("fabien@symfony.com");
    let mut message2 = testing_email("luna@symfony.com");
    add_message_id(&mut message, "some@id");
    add_message_id(&mut message2, "some@id2");

    // ['fabien@symfony.com' => encrypt.crt, 'luna@symfony.com' => encrypt2.crt]
    let encrypter =
        SMimeEncrypter::with_certificates(&[sample("encrypt.crt"), sample("encrypt2.crt")], None)
            .unwrap();

    assert_message_is_encrypted_properly(&encrypter.encrypt(&message).unwrap(), &message);
    assert_message_is_encrypted_properly(&encrypter.encrypt(&message2).unwrap(), &message2);
}

#[test]
fn testEncryptedMessageCanBeSentMoreThanOnce() {
    let mut message = Email::default();
    message
        .from(["noreply@example.com"])
        .unwrap()
        .to(["fabien@symfony.com"])
        .unwrap()
        .text(Some("El Barto was not here".into()), "utf-8")
        .unwrap();
    let encrypted_message = SMimeEncrypter::new(&sample("encrypt.crt"), None)
        .unwrap()
        .encrypt(&message)
        .unwrap();

    let first = encrypted_message.clone();
    let second = encrypted_message;

    assert_eq!(
        first.get_body().unwrap().to_iterable().unwrap().concat(),
        second.get_body().unwrap().to_string().unwrap()
    );
}
