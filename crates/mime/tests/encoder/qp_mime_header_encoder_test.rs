//! QpMimeHeaderEncoderTest.php at symfony/mime v8.2.2.
//!
//! Upstream: symfony/mime Tests/Encoder/QpMimeHeaderEncoderTest.php

use php2rs_rustfony_mime::encoder::{
    EncoderInterface, MimeHeaderEncoderInterface, QpMimeHeaderEncoder,
};

fn encode(input: &[u8], charset: &str) -> Vec<u8> {
    QpMimeHeaderEncoder
        .encode_string(input, Some(charset), 0, 0)
        .unwrap()
}

#[test]
fn testNameIsQ() {
    assert_eq!("Q", QpMimeHeaderEncoder.get_name());
}

#[test]
fn testSpaceAndTabNeverAppear() {
    let encoded = encode(b"a \t b", "utf-8");
    assert!(
        !encoded.iter().any(|&b| b == b' ' || b == b'\t'),
        "encoded-words in headers cannot contain LWSP as per RFC 2047."
    );
}

#[test]
fn testSpaceIsRepresentedByUnderscore() {
    assert_eq!(
        b"a_b".to_vec(),
        encode(b"a b", "utf-8"),
        "Spaces can be represented by more readable underscores as per RFC 2047."
    );
}

#[test]
fn testEqualsAndQuestionAndUnderscoreAreEncoded() {
    assert_eq!(
        b"=3D=3F=5F".to_vec(),
        encode(b"=?_", "utf-8"),
        "Chars =, ? and _ (underscore) may not appear as per RFC 2047."
    );
}

#[test]
fn testParensAndQuotesAreEncoded() {
    assert_eq!(
        b"=28=22=29".to_vec(),
        encode(b"(\")", "utf-8"),
        "Chars (, \" (DQUOTE) and ) may not appear as per RFC 2047."
    );
}

#[test]
fn testOnlyCharactersAllowedInPhrasesAreUsed() {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"!*+-/".contains(&byte);
    for byte in 0x00..=0xffu8 {
        let encoded = encode(&[byte], "iso-8859-1");
        if allowed(byte) {
            assert_eq!(
                vec![byte],
                encoded,
                "Character {byte} should not be encoded."
            );
        } else if byte == 0x20 {
            // special case
            assert_eq!(
                b"_".to_vec(),
                encoded,
                "Space character should be replaced."
            );
        } else {
            assert_eq!(
                format!("={byte:02X}").into_bytes(),
                encoded,
                "Byte {byte} should be encoded."
            );
        }
    }
}

#[test]
fn testEqualsNeverAppearsAtEndOfLine() {
    let mut output = Vec::new();
    for seq in 0..140 {
        // compute the end of line (multiple of 4 chars)
        if seq == 18 * 4 {
            output.extend_from_slice(b"\r\n");
        }
        output.push(b'a');
    }

    assert_eq!(output, encode(&[b'a'; 140], "utf-8"));
}
