//! Port of Symfony\Component\Console\Terminal\Image\ITerm2Protocol.php:
//! the iTerm2 Inline Images Protocol's OSC 1337 sequences
//! (`ESC ] 1337 ; File= [arguments] : [base64 data] BEL`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Terminal/Image/ITerm2Protocol.php

use super::image_protocol_interface::{Decoded, ImageProtocolInterface, detect_image_format, find};

/// `ITerm2Protocol`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ITerm2Protocol;

impl ITerm2Protocol {
    /// `ITerm2Protocol::OSC_START`.
    pub const OSC_START: &'static [u8] = b"\x1b]1337;File=";
    /// `ITerm2Protocol::BEL`.
    pub const BEL: &'static [u8] = b"\x07";
    /// `ITerm2Protocol::ST`.
    pub const ST: &'static [u8] = b"\x1b\\";
}

impl ImageProtocolInterface for ITerm2Protocol {
    fn detect_pasted_image(&self, data: &[u8]) -> bool {
        find(data, Self::OSC_START, 0).is_some()
    }

    fn decode(&self, data: &[u8]) -> Decoded {
        let Some(start) = find(data, Self::OSC_START, 0) else {
            return Decoded::default();
        };

        // OSC accepts either terminator, so the sequence ends at the first one of them
        let terminators = [find(data, Self::BEL, start), find(data, Self::ST, start)];
        let Some(end) = terminators.into_iter().flatten().min() else {
            return Decoded::default();
        };

        let content = &data[(start + Self::OSC_START.len()).min(end)..end];

        let Some(colon_pos) = content.iter().position(|&c| c == b':') else {
            return Decoded::default();
        };

        let payload = &content[colon_pos + 1..];

        let Some(decoded_data) = php2rs_compatibility_tools::value::base64::decode_strict(payload)
        else {
            return Decoded::default();
        };

        let format = detect_image_format(&decoded_data).map(str::to_owned);

        Decoded {
            data: decoded_data,
            format,
        }
    }

    fn encode(&self, image_data: &[u8], max_width: Option<i64>) -> Vec<u8> {
        let mut arguments = vec!["inline=1".to_owned()];

        if let Some(max_width) = max_width.filter(|&w| w != 0) {
            arguments.push(format!("width={max_width}"));
        }

        arguments.push("preserveAspectRatio=1".to_owned());
        let argument_string = arguments.join(";");
        let payload = php2rs_compatibility_tools::value::base64::encode(image_data);

        let mut result = Self::OSC_START.to_vec();
        result.extend_from_slice(argument_string.as_bytes());
        result.push(b':');
        result.extend_from_slice(payload.as_bytes());
        result.extend_from_slice(Self::BEL);
        result
    }

    fn get_name(&self) -> &'static str {
        "iterm2"
    }
}
