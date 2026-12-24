//! Port of Symfony\Component\Console\Tests\Terminal\Image\KittyGraphicsProtocolTest.php.
//!
//! Upstream: symfony/console Tests/Terminal/Image/KittyGraphicsProtocolTest.php

use php2rs_compatibility_tools::value::base64::encode as base64_encode;
use php2rs_rustfony_console::terminal::image::image_protocol_interface::{
    Decoded, ImageProtocolInterface as _,
};
use php2rs_rustfony_console::terminal::image::kitty_graphics_protocol::KittyGraphicsProtocol;

fn bytes(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn decode(data: &[u8]) -> Decoded {
    KittyGraphicsProtocol.decode(data)
}

fn png(fill: u8, length: usize) -> Vec<u8> {
    let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
    data.extend(std::iter::repeat_n(fill, length));
    data
}

#[test]
fn testGetName() {
    assert_eq!("kitty", KittyGraphicsProtocol.get_name());
}

#[test]
fn testDetectPastedImageWithKittySequence() {
    let data = b"some text\x1b_Ga=T,f=100;base64data\x1b\\more text";

    assert!(KittyGraphicsProtocol.detect_pasted_image(data));
}

#[test]
fn testDetectPastedImageWithoutKittySequence() {
    let data = b"just plain text";

    assert!(!KittyGraphicsProtocol.detect_pasted_image(data));
}

#[test]
fn testDecodeValidPayload() {
    let image_data = b"test image data";
    let base64 = base64_encode(image_data);
    let data = bytes(&[b"\x1b_Ga=T,f=100;", base64.as_bytes(), b"\x1b\\"]);

    let result = decode(&data);

    assert_eq!(image_data.to_vec(), result.data);
    assert_eq!(Some("png".to_owned()), result.format);
}

#[test]
fn testDecodeRejectsABellTerminator() {
    let data = bytes(&[
        b"\x1b_Ga=T,f=100;",
        base64_encode(b"test image data").as_bytes(),
        b"\x07",
    ]);

    let result = decode(&data);

    assert_eq!(Vec::<u8>::new(), result.data);
    assert_eq!(None, result.format);
}

#[test]
fn testDecodeStopsAtTheStringTerminatorWhenThePayloadHoldsABell() {
    let data = bytes(&[
        b"\x1b_Ga=T,f=100;",
        base64_encode(b"test image data").as_bytes(),
        b"\x07junk\x1b\\",
    ]);

    let result = decode(&data);

    assert_eq!(Vec::<u8>::new(), result.data);
    assert_eq!(None, result.format);
}

#[test]
fn testDecodeInvalidBase64() {
    let result = decode(b"\x1b_Ga=T,f=100;not-valid-base64!!!\x1b\\");

    assert_eq!(Vec::<u8>::new(), result.data);
    assert_eq!(None, result.format);
}

#[test]
fn testDecodeWithNoPayload() {
    let result = decode(b"just text");

    assert_eq!(Vec::<u8>::new(), result.data);
    assert_eq!(None, result.format);
}

#[test]
fn testDecodeWithNoTerminator() {
    let data = bytes(&[b"\x1b_Ga=T,f=100;", base64_encode(b"test").as_bytes()]);

    assert_eq!(Vec::<u8>::new(), decode(&data).data);
}

#[test]
fn testDecodeWithNoSemicolon() {
    assert_eq!(Vec::<u8>::new(), decode(b"\x1b_Ga=T,f=100\x1b\\").data);
}

#[test]
fn testEncode() {
    let image_data = png(0, 10);

    let encoded = KittyGraphicsProtocol.encode(&image_data, None);

    assert!(encoded.starts_with(b"\x1b_G"));
    assert!(encoded.ends_with(b"\x1b\\"));
    assert!(contains(&encoded, base64_encode(&image_data).as_bytes()));
}

#[test]
fn testEncodeWithMaxWidth() {
    let encoded = KittyGraphicsProtocol.encode(&png(0, 10), Some(50));

    assert!(contains(&encoded, b"c=50"));
}

#[test]
fn testEncodePngFormat() {
    let encoded = KittyGraphicsProtocol.encode(&png(0, 10), None);

    assert!(contains(&encoded, b"f=100"));
}

#[test]
fn testEncodeRejectsNonPngFormats() {
    let protocol = KittyGraphicsProtocol;

    assert_eq!(
        Vec::<u8>::new(),
        protocol.encode(b"\xFF\xD8\xFFjpg data", None)
    );
    assert_eq!(
        Vec::<u8>::new(),
        protocol.encode(b"GIF89a\x00\x00\x00\x00", None)
    );
    assert_eq!(
        Vec::<u8>::new(),
        protocol.encode(b"RIFF    WEBP\x00\x00\x00\x00", None)
    );
    assert_eq!(Vec::<u8>::new(), protocol.encode(b"not an image", None));
}

#[test]
fn testDecodeChunkedPayload() {
    let first = base64_encode(b"chunk one");
    let second = base64_encode(b"chunk two");
    let data = bytes(&[
        b"\x1b_Ga=T,f=100,m=1;",
        first.as_bytes(),
        b"\x1b\\\x1b_Gm=0;",
        second.as_bytes(),
        b"\x1b\\",
    ]);

    let result = decode(&data);

    assert_eq!(b"chunk onechunk two".to_vec(), result.data);
    assert_eq!(Some("png".to_owned()), result.format);
}

#[test]
fn testDecodeIncompleteChunkedPayload() {
    let data = bytes(&[
        b"\x1b_Ga=T,f=100,m=1;",
        base64_encode(b"chunk one").as_bytes(),
        b"\x1b\\",
    ]);

    let result = decode(&data);

    assert_eq!(Vec::<u8>::new(), result.data);
    assert_eq!(None, result.format);
}

#[test]
fn testDecodeStopsAtTheEndOfTheImage() {
    let data = bytes(&[
        b"\x1b_Ga=T,f=100,m=0;",
        base64_encode(b"image data").as_bytes(),
        b"\x1b\\\x1b_Ga=T,f=100;",
        base64_encode(b"another image").as_bytes(),
        b"\x1b\\",
    ]);

    assert_eq!(b"image data".to_vec(), decode(&data).data);
}

#[test]
fn testEncodedChunkedPayloadCanBeDecoded() {
    let image_data = png(1, 10000);
    let protocol = KittyGraphicsProtocol;

    let encoded = protocol.encode(&image_data, None);
    let result = protocol.decode(&encoded);

    assert!(encoded.windows(3).filter(|w| w == b"\x1b_G").count() > 1);
    assert_eq!(image_data, result.data);
    assert_eq!(Some("png".to_owned()), result.format);
}

#[test]
fn testDecodeDifferentFormats() {
    let data = bytes(&[
        b"\x1b_Gf=24;",
        base64_encode(b"rgb data").as_bytes(),
        b"\x1b\\",
    ]);
    assert_eq!(Some("rgb".to_owned()), decode(&data).format);

    let data = bytes(&[
        b"\x1b_Gf=32;",
        base64_encode(b"rgba data").as_bytes(),
        b"\x1b\\",
    ]);
    assert_eq!(Some("rgba".to_owned()), decode(&data).format);
}
