//! PgpEncryptedPartTest.php, PgpSignedPartTest.php,
//! PgpEncryptedInitializationPartTest.php, PgpEncryptedMessagePartTest.php,
//! PgpKeyPartTest.php and PgpSignaturePartTest.php at symfony/mime v8.2.3.
//!
//! Upstream: symfony/mime Tests/Part/Multipart/PgpEncryptedPartTest.php Tests/Part/Multipart/PgpSignedPartTest.php Tests/Part/PgpEncryptedInitializationPartTest.php Tests/Part/PgpEncryptedMessagePartTest.php Tests/Part/PgpKeyPartTest.php Tests/Part/PgpSignaturePartTest.php

use php2rs_rustfony_mime::Class;
use php2rs_rustfony_mime::part::{MultipartPart, Part, Pgp, PgpPart, TextPart};
use php2rs_rustfony_mime::serialization::{
    serialize_part, serialize_part_data, serialize_payload, unserialize_part,
};

use crate::common::gadget;

fn assert_contains(part: impl Into<Part>, expected: &[&str]) {
    let string = String::from_utf8(part.into().to_string().unwrap()).unwrap();
    for text in expected {
        assert!(string.contains(text), "{text} not found in {string}");
    }
}

#[test]
fn testPGPEncryptedPart() {
    assert_contains(
        MultipartPart::pgp_encrypted([]).unwrap(),
        &[
            "Content-Type: multipart/encrypted",
            "protocol=\"application/pgp-encrypted\"",
        ],
    );
}

#[test]
fn testPGPSignedPart() {
    let text = Part::Text(TextPart::plain("Test").unwrap());
    assert_contains(
        MultipartPart::pgp_signed("SHA512", [text]).unwrap(),
        &[
            "Content-Type: multipart/signed",
            "micalg=pgp-sha512",
            "protocol=\"application/pgp-signature\"",
        ],
    );
}

#[test]
fn testPGPEncryptedInitializationPart() {
    assert_contains(
        PgpPart::encrypted_initialization().unwrap(),
        &[
            "Content-Type: application/pgp-encrypted",
            "Content-Disposition: attachment",
            "\r\n\r\nVersion: 1\r\n",
        ],
    );
}

#[test]
fn testPGPEncryptedMessagePart() {
    assert_contains(
        PgpPart::encrypted_message("").unwrap(),
        &[
            "Content-Type: application/octet-stream",
            "Content-Disposition: inline",
            "filename=msg.asc",
        ],
    );
}

#[test]
fn testPGPKeyPartWithStandardKeyName() {
    assert_contains(
        PgpPart::key("", None).unwrap(),
        &[
            "Content-Type: application/pgp-key",
            "Content-Disposition: attachment",
            "filename=public-key.asc",
        ],
    );
}

#[test]
fn testPGPKeyPartWithCustomKeyName() {
    assert_contains(
        PgpPart::key("", Some("custom.asc")).unwrap(),
        &[
            "Content-Type: application/pgp-key",
            "Content-Disposition: attachment",
            "filename=custom.asc",
        ],
    );
}

#[test]
fn testPGPSignaturePart() {
    assert_contains(
        PgpPart::signature("").unwrap(),
        &[
            "Content-Type: application/pgp-signature",
            "name=OpenPGP_signature.asc",
            "Content-Disposition: attachment",
            "filename=OpenPGP_signature",
            "Content-Description: OpenPGP digital signature",
        ],
    );
}

#[test]
fn testSerialize() {
    let signature =
        "-----BEGIN PGP SIGNATURE-----\r\n\r\nc2lnbmF0dXJl\r\n-----END PGP SIGNATURE-----\r\n";
    let mut part = Part::Pgp(PgpPart::signature(signature).unwrap());
    let string = part.to_string().unwrap();

    let restored = unserialize_part(&serialize_part(&mut part).unwrap()).unwrap();
    assert_eq!(string, restored.unwrap().to_string().unwrap());
}

/// The gadget is an object of an unknown class: no PHP code can run.
#[test]
fn testUnserializeRejectsObjectInBody() {
    let mut part = Part::Pgp(PgpPart::signature("signature").unwrap());
    let mut data = serialize_part_data(&mut part).unwrap();
    data.insert("body", gadget("PgpSignaturePartTestToStringGadget"));

    let payload = serialize_payload(Pgp::Signature.class(), &data);
    let error = unserialize_part(&payload).unwrap_err();
    assert_eq!(Class::BadMethodCall, error.class());
}
