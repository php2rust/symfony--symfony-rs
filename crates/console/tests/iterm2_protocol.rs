//! Port of Symfony\Component\Console\Tests\Terminal\Image\ITerm2ProtocolTest.php.
//!
//! Upstream: symfony/console Tests/Terminal/Image/ITerm2ProtocolTest.php

use php2rs_compatibility_tools::value::base64::encode as base64_encode;
use php2rs_rustfony_console::terminal::image::image_protocol_interface::{
    Decoded, ImageProtocolInterface as _,
};
use php2rs_rustfony_console::terminal::image::iterm2_protocol::ITerm2Protocol;

fn bytes(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn decode(data: &[u8]) -> Decoded {
    ITerm2Protocol.decode(data)
}

/// `"\x1b]1337;File=inline=1:".base64_encode($data)."\x07"`.
fn inline(data: &[u8]) -> Vec<u8> {
    bytes(&[
        b"\x1b]1337;File=inline=1:",
        base64_encode(data).as_bytes(),
        b"\x07",
    ])
}

fn padded(prefix: &[u8]) -> Vec<u8> {
    let mut data = prefix.to_vec();
    data.extend_from_slice(&[0; 10]);
    data
}

#[test]
fn testGetName() {
    assert_eq!("iterm2", ITerm2Protocol.get_name());
}

#[test]
fn testDetectPastedImageWithITerm2Sequence() {
    let data = b"some text\x1b]1337;File=inline=1:base64data\x07more text";

    assert!(ITerm2Protocol.detect_pasted_image(data));
}

#[test]
fn testDetectPastedImageWithoutITerm2Sequence() {
    assert!(!ITerm2Protocol.detect_pasted_image(b"just plain text"));
}

#[test]
fn testDecodeValidPayload() {
    let image_data = b"test image data";

    assert_eq!(image_data.to_vec(), decode(&inline(image_data)).data);
}

#[test]
fn testDecodeWithStTerminator() {
    let image_data = b"test image data";
    let data = bytes(&[
        b"\x1b]1337;File=inline=1:",
        base64_encode(image_data).as_bytes(),
        b"\x1b\\",
    ]);

    assert_eq!(image_data.to_vec(), decode(&data).data);
}

#[test]
fn testDecodeWithStTerminatorFollowedByABell() {
    let image_data = b"test image data";
    let data = bytes(&[
        b"\x1b]1337;File=inline=1:",
        base64_encode(image_data).as_bytes(),
        b"\x1b\\ trailing \x07",
    ]);

    assert_eq!(image_data.to_vec(), decode(&data).data);
}

#[test]
fn testDecodeStopsAtTheEndOfTheImage() {
    let image_data = b"test image data";
    let data = bytes(&[
        b"\x1b]1337;File=inline=1:",
        base64_encode(image_data).as_bytes(),
        b"\x1b\\",
        &inline(b"another image"),
    ]);

    assert_eq!(image_data.to_vec(), decode(&data).data);
}

#[test]
fn testDecodeInvalidBase64() {
    let result = decode(b"\x1b]1337;File=inline=1:not-valid-base64!!!\x07");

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
    let data = bytes(&[
        b"\x1b]1337;File=inline=1:",
        base64_encode(b"test").as_bytes(),
    ]);

    assert_eq!(Vec::<u8>::new(), decode(&data).data);
}

#[test]
fn testDecodeWithNoColon() {
    assert_eq!(
        Vec::<u8>::new(),
        decode(b"\x1b]1337;File=inline=1\x07").data
    );
}

#[test]
fn testEncode() {
    let image_data = b"test image data";

    let encoded = ITerm2Protocol.encode(image_data, None);

    assert!(encoded.starts_with(b"\x1b]1337;File="));
    assert!(encoded.ends_with(b"\x07"));
    assert!(contains(&encoded, b"inline=1"));
    assert!(contains(&encoded, base64_encode(image_data).as_bytes()));
}

#[test]
fn testEncodeWithMaxWidth() {
    let encoded = ITerm2Protocol.encode(b"test image data", Some(50));

    assert!(contains(&encoded, b"width=50"));
}

#[test]
fn testEncodePreservesAspectRatio() {
    let encoded = ITerm2Protocol.encode(b"test image data", None);

    assert!(contains(&encoded, b"preserveAspectRatio=1"));
}

#[test]
fn testDecodeDetectsPngFormat() {
    let data = inline(&padded(b"\x89PNG\r\n\x1a\n"));

    assert_eq!(Some("png".to_owned()), decode(&data).format);
}

#[test]
fn testDecodeDetectsJpegFormat() {
    let data = inline(&padded(b"\xFF\xD8\xFF"));

    assert_eq!(Some("jpg".to_owned()), decode(&data).format);
}

#[test]
fn testDecodeDetectsGifFormat() {
    let data = inline(&padded(b"GIF89a"));

    assert_eq!(Some("gif".to_owned()), decode(&data).format);
}

#[test]
fn testDecodeDetectsWebpFormat() {
    let data = inline(&padded(b"RIFF\x00\x00\x00\x00WEBP"));

    assert_eq!(Some("webp".to_owned()), decode(&data).format);
}
