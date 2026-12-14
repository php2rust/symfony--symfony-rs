//! Port of Symfony\Component\Console\Terminal\Image\ImageProtocolInterface.php:
//! a terminal protocol for pasting and showing images.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Terminal/Image/ImageProtocolInterface.php

/// `decode()`'s `['data' => ..., 'format' => ...]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Decoded {
    /// The image bytes; empty when the payload cannot be decoded.
    pub data: Vec<u8>,
    /// `png`, `jpg`, `gif`, `webp`, `rgb`, `rgba` or `None`.
    pub format: Option<String>,
}

/// `ImageProtocolInterface`.
pub trait ImageProtocolInterface: Send + Sync {
    /// `detectPastedImage($data)`: whether the data holds an image of
    /// this protocol.
    fn detect_pasted_image(&self, data: &[u8]) -> bool;

    /// `decode($data)`.
    fn decode(&self, data: &[u8]) -> Decoded;

    /// `encode($imageData, $maxWidth)`: the sequence that shows the
    /// image.
    fn encode(&self, image_data: &[u8], max_width: Option<i64>) -> Vec<u8>;

    /// `getName()`.
    fn get_name(&self) -> &'static str;
}

/// `detectImageFormat()` of both protocols.
pub(crate) fn detect_image_format(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if data.starts_with(b"\xFF\xD8\xFF") {
        Some("jpg")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("gif")
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP".as_slice()) {
        Some("webp")
    } else {
        None
    }
}

/// `strpos($haystack, $needle, $offset)`.
pub(crate) fn find(haystack: &[u8], needle: &[u8], offset: usize) -> Option<usize> {
    if offset > haystack.len() {
        return None;
    }
    haystack[offset..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|at| at + offset)
}
