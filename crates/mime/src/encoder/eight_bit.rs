//! Port of Symfony\Component\Mime\Encoder\EightBitContentEncoder.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Encoder/EightBitContentEncoder.php

use std::io::Read;

use super::{ContentEncoderInterface, EncoderInterface, READ_LENGTH, read_all};
use crate::exception::Result;

/// `EightBitContentEncoder`: the content as it is.
#[derive(Debug, Clone, Copy, Default)]
pub struct EightBitContentEncoder;

impl EncoderInterface for EightBitContentEncoder {
    fn encode_string(
        &self,
        string: &[u8],
        _charset: Option<&str>,
        _first_line_offset: i64,
        _max_line_length: i64,
    ) -> Result<Vec<u8>> {
        Ok(string.to_vec())
    }
}

impl ContentEncoderInterface for EightBitContentEncoder {
    fn encode_byte_stream(
        &self,
        stream: &mut dyn Read,
        _max_line_length: i64,
    ) -> Result<Vec<Vec<u8>>> {
        let bytes = read_all(stream)?;
        Ok(bytes.chunks(READ_LENGTH).map(<[u8]>::to_vec).collect())
    }

    fn get_name(&self) -> &'static str {
        "8bit"
    }
}
