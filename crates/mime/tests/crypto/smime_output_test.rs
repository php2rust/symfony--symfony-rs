//! The parts `SMimeSigner` and `SMimeEncrypter` build from OpenSSL's output,
//! against PHP 8.4.27 (OpenSSL 3.0.22, php:8.4.27-cli-bookworm) running
//! upstream's classes on the same message: the part headers and the start
//! of the body. The boundary and the signature are random, so the
//! boundary is masked and only the fixed start of the DER data is
//! compared.
//!
//! Upstream: none

use php2rs_rustfony_mime::Message;
use php2rs_rustfony_mime::crypto::{SMimeEncrypter, SMimeSigner};
use php2rs_rustfony_mime::header::Headers;
use php2rs_rustfony_mime::part::{Part, TextPart};

use super::smime_test_case::{date, sample};

fn message() -> Message {
    let mut headers = Headers::default();
    headers
        .add_date_header("Date", date())
        .unwrap()
        .add_mailbox_list_header("From", ["fabien@symfony.com"])
        .unwrap()
        .add_id_header("Message-ID", ["a@b"])
        .unwrap();
    Message::new(
        Some(headers),
        Some(Part::Text(TextPart::plain("content").unwrap())),
    )
}

/// OpenSSL's boundary (`----` and 32 hex digits) in the headers.
fn boundary(headers: &str) -> &str {
    let start = headers.find("boundary=----").unwrap() + 9;
    &headers[start..start + 36]
}

#[test]
fn signed_part_matches_php() {
    let smime_signer =
        SMimeSigner::new(&sample("sign.crt"), &sample("sign.key"), None, None, None).unwrap();
    let signed_message = smime_signer.sign(&message()).unwrap();
    let body = signed_message.get_body().unwrap();
    let headers =
        String::from_utf8(body.get_prepared_headers().unwrap().to_string().unwrap()).unwrap();
    let start = String::from_utf8(body.body_to_string().unwrap()[..400].to_vec()).unwrap();
    let boundary = boundary(&headers).to_owned();
    let headers = headers.replace(&boundary, "----BOUNDARY");
    let start = start.replace(&boundary, "----BOUNDARY");
    assert_eq!(
        "Content-Type: multipart/signed; protocol=\"application/x-pkcs7-signature\";\r\n micalg=sha-256; boundary=----BOUNDARY\r\n",
        headers
    );
    assert_eq!(
        "This is an S/MIME signed message\r\n\r\n------BOUNDARY\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\ncontent\r\n------BOUNDARY\r\nContent-Type: application/x-pkcs7-signature; name=\"smime.p7s\"\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename=\"smime.p7s\"\r\n\r\nMIIF/gYJKoZIhvcNAQcCoIIF7zCCBesC",
        start
    );
}

#[test]
fn encrypted_message_matches_php() {
    let smime_encrypter = SMimeEncrypter::new(&sample("encrypt.crt"), None).unwrap();
    let encrypted_message = smime_encrypter.encrypt(&message()).unwrap();
    let string = encrypted_message.to_string().unwrap();
    assert_eq!(
        "Date: Sun, 07 Apr 2019 10:36:30 +0200\r\nFrom: fabien@symfony.com\r\nMessage-ID: <a@b>\r\nMIME-Version: 1.0\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; name=smime.p7m\r\nContent-Type: application/pkcs7-mime; smime-type=enveloped-data;\r\n name=smime.p7m\r\n\r\nMIICmgYJKoZIhvcNAQcDoIICizCC",
        String::from_utf8_lossy(&string[..300])
    );
}
