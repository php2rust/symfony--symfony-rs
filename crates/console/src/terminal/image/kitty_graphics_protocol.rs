//! Port of Symfony\Component\Console\Terminal\Image\KittyGraphicsProtocol.php:
//! the Kitty Graphics Protocol's APC sequences (`ESC _ G <control
//! data>;<payload> ESC \`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Terminal/Image/KittyGraphicsProtocol.php

use php2rs_compatibility_tools::value as php_value;

use super::image_protocol_interface::{Decoded, ImageProtocolInterface, detect_image_format, find};

/// `KittyGraphicsProtocol`.
#[derive(Debug, Clone, Copy, Default)]
pub struct KittyGraphicsProtocol;

impl KittyGraphicsProtocol {
    /// `KittyGraphicsProtocol::APC_START`.
    pub const APC_START: &'static [u8] = b"\x1b_G";
    /// `KittyGraphicsProtocol::ST`.
    pub const ST: &'static [u8] = b"\x1b\\";

    /// `parseFormat()`.
    fn parse_format(control_data: &[u8]) -> Option<String> {
        let format = match parse_control_value(control_data, b"f")? {
            b"24" => "rgb",
            b"32" => "rgba",
            b"100" => "png",
            _ => return None,
        };
        Some(format.to_owned())
    }
}

/// `parseControlValue()`: the value of `key` in `k=v,k=v`.
fn parse_control_value<'a>(control_data: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    control_data.split(|&c| c == b',').find_map(|pair| {
        let at = pair.iter().position(|&c| c == b'=')?;
        (&pair[..at] == key).then(|| &pair[at + 1..])
    })
}

impl ImageProtocolInterface for KittyGraphicsProtocol {
    fn detect_pasted_image(&self, data: &[u8]) -> bool {
        find(data, Self::APC_START, 0).is_some()
    }

    fn decode(&self, data: &[u8]) -> Decoded {
        let Some(start) = find(data, Self::APC_START, 0) else {
            return Decoded::default();
        };

        let mut offset = start;
        let mut payload = Vec::new();
        let mut format = None;

        // A single image is split into several APC sequences when its payload is
        // larger than the maximum chunk size; all of them but the last one carry
        // "m=1" in their control data.
        loop {
            let Some(end) = find(data, Self::ST, offset) else {
                return Decoded::default();
            };

            let content = &data[(offset + Self::APC_START.len()).min(end)..end];

            let Some(semicolon_pos) = content.iter().position(|&c| c == b';') else {
                return Decoded::default();
            };

            let control_data = &content[..semicolon_pos];
            payload.extend_from_slice(&content[semicolon_pos + 1..]);
            if format.is_none() {
                format = Self::parse_format(control_data);
            }
            offset = end + Self::ST.len();

            if parse_control_value(control_data, b"m") != Some(b"1".as_slice()) {
                break;
            }

            if !data[offset..].starts_with(Self::APC_START) {
                // more chunks were announced but none follows: the image is incomplete
                return Decoded::default();
            }
        }

        match php_value::base64::decode_strict(&payload) {
            Some(data) => Decoded { data, format },
            None => Decoded::default(),
        }
    }

    fn encode(&self, image_data: &[u8], max_width: Option<i64>) -> Vec<u8> {
        if detect_image_format(image_data) != Some("png") {
            return Vec::new();
        }

        let mut control_parts = vec!["a=T".to_owned(), "f=100".to_owned()];

        if let Some(max_width) = max_width {
            control_parts.push(format!("c={max_width}"));
        }

        let control_data = control_parts.join(",");
        let payload = php_value::base64::encode(image_data);
        let max_chunk_size = 4096;

        let mut result = Vec::new();
        if payload.len() <= max_chunk_size {
            result.extend_from_slice(Self::APC_START);
            result.extend_from_slice(control_data.as_bytes());
            result.push(b';');
            result.extend_from_slice(payload.as_bytes());
            result.extend_from_slice(Self::ST);
            return result;
        }

        let chunks: Vec<&[u8]> = payload.as_bytes().chunks(max_chunk_size).collect();
        for (i, chunk) in chunks.iter().enumerate() {
            let is_last = i == chunks.len() - 1;
            let more = if is_last { '0' } else { '1' };
            let chunk_control = if i > 0 {
                format!("m={more}")
            } else {
                format!("{control_data},m={more}")
            };
            result.extend_from_slice(Self::APC_START);
            result.extend_from_slice(chunk_control.as_bytes());
            result.push(b';');
            result.extend_from_slice(chunk);
            result.extend_from_slice(Self::ST);
        }
        result
    }

    fn get_name(&self) -> &'static str {
        "kitty"
    }
}
