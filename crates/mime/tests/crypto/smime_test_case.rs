//! SMimeTestCase.php at symfony/mime v8.1.10: the helpers of the S/MIME
//! tests. `$this->samplesDir` is upstream's `Tests/_data`, copied to
//! `tests/fixtures/_data`. PHP's `openssl_pkcs7_verify()` and
//! `openssl_pkcs7_decrypt()` are OpenSSL's `SMIME_read_PKCS7()`,
//! `PKCS7_verify()` and `PKCS7_decrypt()`, called here through the
//! `openssl` crate.
//!
//! Upstream: symfony/mime Tests/Crypto/SMimeTestCase.php

use openssl::pkcs7::{Pkcs7, Pkcs7Flags};
use openssl::pkey::PKey;
use openssl::stack::Stack;
use openssl::x509::X509;
use openssl::x509::store::X509StoreBuilder;
use php_date::{DateTimeImmutable, DateTimeZone};
use symfony_mime::crypto::MessageRef;
use symfony_mime::{Email, Message};

use crate::common::fixtures;

/// `$this->samplesDir.$name`.
pub fn sample(name: &str) -> String {
    format!("{}/_data/{name}", fixtures())
}

/// `new \DateTimeImmutable('2019-04-07 10:36:30', new
/// \DateTimeZone('Europe/Paris'))`.
pub fn date() -> DateTimeImmutable {
    let zone = DateTimeZone::new("Europe/Paris").unwrap();
    DateTimeImmutable::new("2019-04-07 10:36:30", Some(&zone)).unwrap()
}

/// `(new Email())->date(...)->to($to)->subject('Testing')
/// ->from('noreply@example.com')->text('El Barto was not here')`.
pub fn testing_email(to: &str) -> Email {
    let mut e = Email::default();
    e.date(date())
        .unwrap()
        .to([to])
        .unwrap()
        .subject("Testing")
        .unwrap()
        .from(["noreply@example.com"])
        .unwrap()
        .text(Some("El Barto was not here".into()), "utf-8")
        .unwrap();
    e
}

/// `$message->getHeaders()->addIdHeader('Message-ID', $id)`.
pub fn add_message_id(e: &mut Email, id: &str) {
    e.get_headers_mut()
        .add_id_header("Message-ID", [id])
        .unwrap();
}

/// `assertMessageHeaders()`.
pub fn assert_message_headers<'a>(message: &Message, original: impl Into<MessageRef<'a>>) {
    let original = original.into();
    let message_string = String::from_utf8_lossy(&message.to_string().unwrap()).into_owned();
    assert!(!message_string.to_lowercase().contains("bcc: "));
    if original.get_headers().has("Bcc") {
        assert_eq!(
            original.get_headers().get("Bcc"),
            message.get_headers().get("Bcc")
        );
    }
    if original.get_headers().has("Subject") {
        assert_eq!(
            original.get_headers().get("Subject"),
            message.get_prepared_headers().unwrap().get("Subject")
        );
        assert!(message_string.to_lowercase().contains("subject:"));
    }
}

/// `openssl_pkcs7_verify($file, 0, $signers, [$this->samplesDir.'ca.crt'])`.
pub fn pkcs7_verify(message: &[u8]) -> bool {
    let Ok((p7, content)) = Pkcs7::from_smime(message) else {
        return false;
    };
    let ca = X509::from_pem(&std::fs::read(sample("ca.crt")).unwrap()).unwrap();
    let mut store = X509StoreBuilder::new().unwrap();
    store.add_cert(ca).unwrap();
    let store = store.build();
    let certs = Stack::new().unwrap();
    p7.verify(
        &certs,
        &store,
        content.as_deref(),
        None,
        Pkcs7Flags::empty(),
    )
    .is_ok()
}

/// `openssl_pkcs7_decrypt($file, $output, 'file://'.encrypt.crt,
/// 'file://'.encrypt.key)`: the output, or `None` (PHP's `false`).
pub fn pkcs7_decrypt(message: &[u8]) -> Option<Vec<u8>> {
    let (p7, _) = Pkcs7::from_smime(message).ok()?;
    let cert = X509::from_pem(&std::fs::read(sample("encrypt.crt")).ok()?).ok()?;
    let key = PKey::private_key_from_pem(&std::fs::read(sample("encrypt.key")).ok()?).ok()?;
    p7.decrypt(&key, &cert, Pkcs7Flags::DETACHED).ok()
}

/// `str_replace("\r", '', $s)`.
pub fn without_cr(s: &[u8]) -> Vec<u8> {
    s.iter().copied().filter(|&b| b != b'\r').collect()
}
