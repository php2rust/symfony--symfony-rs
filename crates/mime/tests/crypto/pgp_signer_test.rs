//! PgpSignerTest.php at symfony/mime v8.2.2.
//!
//! Upstream: symfony/mime Tests/Crypto/PgpSignerTest.php

use php2rs_rustfony_mime::Message;
use php2rs_rustfony_mime::crypto::{PgpOptions, PgpProcess, PgpSigner};
use php2rs_rustfony_mime::part::{Multipart, Part, Pgp};
use rstest::rstest;

use super::pgp_testing_process::{KEY_PASSWORD, email, key, pulli, skipped_without_gpg, verify};

fn signer(public_key: Option<&str>) -> PgpSigner {
    PgpSigner::new(
        &key("pgp_test_secret_key"),
        public_key,
        Some(KEY_PASSWORD),
        PgpOptions::default(),
    )
}

/// The signed part and the signature of a signed message.
fn signed_parts(message: &Message) -> (Part, Vec<u8>) {
    let Some(Part::Multipart(body)) = message.get_body() else {
        panic!("Message is not signed.");
    };
    assert!(matches!(body.kind(), Multipart::PgpSigned));
    let mut parts = body.get_parts().unwrap();
    let Some(Part::Pgp(signature)) = parts.pop() else {
        panic!("Not a PgpSignaturePart.");
    };
    assert_eq!(Pgp::Signature, signature.kind());
    let signed = parts.pop().unwrap();
    assert_eq!(0, parts.len());
    (signed, signature.body_to_string())
}

/// `normalize()`: each line break as `\r\n`.
fn normalize(part: &[u8]) -> String {
    String::from_utf8_lossy(part)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n")
}

/// What both signing tests check of the signature.
fn assert_signature(signed_message: &Message, original_body: &Part) {
    let (signed, signature) = signed_parts(signed_message);
    let text = String::from_utf8_lossy(&signature);
    assert!(text.contains("-----BEGIN PGP SIGNATURE-----"));
    assert!(text.contains("-----END PGP SIGNATURE-----"));

    let original_body = normalize(&original_body.to_string().unwrap()) + "\r\n";
    let body = signed_message.get_body().unwrap().to_string().unwrap();
    assert!(String::from_utf8_lossy(&body).contains(&original_body));

    assert!(verify(
        &signed.to_string().unwrap(),
        &signature,
        &key("pgp_test_public_key")
    ));
}

#[test]
fn testPgpProcessCanSignCorrectly() {
    if skipped_without_gpg() {
        return;
    }
    let output = PgpProcess::default()
        .sign(
            b"Hello there!",
            &key("pgp_test_secret_key"),
            Some(KEY_PASSWORD),
        )
        .unwrap();

    assert!(verify(
        b"Hello there!",
        &output,
        &key("pgp_test_public_key")
    ));
    assert!(!verify(b"Hello there!", &output, &key("other_public_key")));
}

#[test]
fn testSigningWithPublicKey() {
    if skipped_without_gpg() {
        return;
    }
    let mut email = email("Hello there!\n\nHow are you?");
    email.to([pulli()]).unwrap();

    let signed_message = signer(Some(&key("pgp_test_public_key")))
        .sign(&email)
        .unwrap();

    let (Part::Multipart(signed), _) = signed_parts(&signed_message) else {
        panic!("SignedPart is not a MixedPart.");
    };
    assert!(matches!(signed.kind(), Multipart::Mixed));
    let parts = signed.get_parts().unwrap();
    let [Part::Text(_), Part::Pgp(public_key)] = &parts[..] else {
        panic!("Not a text part and a key part.");
    };
    assert_eq!(Pgp::Key, public_key.kind());
    assert_signature(&signed_message, &email.get_body().unwrap());
}

#[test]
fn testSigningWithoutPublicKey() {
    if skipped_without_gpg() {
        return;
    }
    let mut email = email("Hello there!\n\nHow are you?");
    email.to([pulli()]).unwrap();

    let signed_message = signer(None).sign(&email).unwrap();

    assert!(matches!(signed_parts(&signed_message).0, Part::Text(_)));
    assert_signature(&signed_message, &email.get_body().unwrap());
}

/// The detached signature must stay valid when verified against the exact
/// bytes that are transmitted, including bodies with trailing whitespace
/// or CRLF endings (RFC 3156 canonicalization).
#[rstest]
#[case::simple("Hello there!\n\nHow are you?")]
#[case::trailing_whitespace("Line with trailing space   \nand a tab\t\n")]
#[case::crlf("Hello\r\nWorld\r\n")]
fn testSignatureVerifiesAgainstTransmittedBytes(#[case] text: &str) {
    if skipped_without_gpg() {
        return;
    }
    let mut email = email(text);
    email.to([pulli()]).unwrap();

    let signed = signer(Some(&key("pgp_test_public_key")))
        .sign(&email)
        .unwrap();
    let (signed_part, signature) = signed_parts(&signed);

    assert!(verify(
        &signed_part.to_string().unwrap(),
        &signature,
        &key("pgp_test_public_key")
    ));
}
