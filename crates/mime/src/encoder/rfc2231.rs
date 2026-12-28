//! Port of Symfony\Component\Mime\Encoder\Rfc2231Encoder.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Encoder/Rfc2231Encoder.php

use php2rs_compatibility_tools::value::url::rawurlencode;

use super::EncoderInterface;
use crate::character_stream::CharacterStream;
use crate::exception::Result;

/// `Rfc2231Encoder`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rfc2231Encoder;

impl EncoderInterface for Rfc2231Encoder {
    fn encode_string(
        &self,
        string: &[u8],
        charset: Option<&str>,
        first_line_offset: i64,
        max_line_length: i64,
    ) -> Result<Vec<u8>> {
        let mut lines: Vec<Vec<u8>> = vec![Vec::new()];
        let max_line_length = if max_line_length <= 0 {
            75
        } else {
            max_line_length
        };
        let mut stream = CharacterStream::new(string, charset);
        let mut this_line_length = max_line_length - first_line_offset;
        while let Some(char) = stream.read(4) {
            let encoded = rawurlencode(&char);
            let current = lines.last().map_or(0, Vec::len);
            if current != 0
                && i64::try_from(current + encoded.len()).unwrap_or(i64::MAX) > this_line_length
            {
                lines.push(Vec::new());
                this_line_length = max_line_length;
            }
            if let Some(line) = lines.last_mut() {
                line.extend_from_slice(&encoded);
            }
        }
        Ok(lines.join(&b"\r\n"[..]))
    }
}
