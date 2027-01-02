//! Port of Symfony\Component\Mime\Encoder\EncoderInterface,
//! `ContentEncoderInterface`, `MimeHeaderEncoderInterface` and
//! `AddressEncoderInterface`, with the encoders of the namespace.
//!
//! A PHP stream resource is a [`std::io::Read`]; `encodeByteStream()`'s
//! generator is the list of chunks it yields.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Encoder/EncoderInterface.php Encoder/ContentEncoderInterface.php Encoder/MimeHeaderEncoderInterface.php Encoder/AddressEncoderInterface.php

use std::io::Read;

use crate::exception::Result;

mod base64;
mod eight_bit;
mod idn_address;
mod qp;
mod rfc2231;

pub use base64::{Base64ContentEncoder, Base64Encoder, Base64MimeHeaderEncoder};
pub use eight_bit::EightBitContentEncoder;
pub use idn_address::IdnAddressEncoder;
pub use qp::{QpContentEncoder, QpEncoder, QpMimeHeaderEncoder};
pub use rfc2231::Rfc2231Encoder;

/// `EncoderInterface`.
pub trait EncoderInterface: Send + Sync {
    /// `encodeString($string, $charset, $firstLineOffset,
    /// $maxLineLength)`: `charset` `None` is PHP's `null`, and a
    /// `max_line_length` of 0 the encoding's default.
    fn encode_string(
        &self,
        string: &[u8],
        charset: Option<&str>,
        first_line_offset: i64,
        max_line_length: i64,
    ) -> Result<Vec<u8>>;
}

/// `ContentEncoderInterface`.
pub trait ContentEncoderInterface: EncoderInterface {
    /// `encodeByteStream($stream, $maxLineLength)`: the chunks it yields.
    fn encode_byte_stream(
        &self,
        stream: &mut dyn Read,
        max_line_length: i64,
    ) -> Result<Vec<Vec<u8>>>;

    /// `getName()`: the MIME name of the encoding.
    fn get_name(&self) -> &'static str;
}

/// `MimeHeaderEncoderInterface` (with `EncoderInterface`, as every
/// implementation has both).
pub trait MimeHeaderEncoderInterface: EncoderInterface {
    /// `getName()`: the MIME name of the encoding.
    fn get_name(&self) -> &'static str;
}

/// `AddressEncoderInterface`.
pub trait AddressEncoderInterface: Send + Sync {
    /// `encodeString($address)`; an `AddressEncoderException` when the
    /// address cannot be encoded.
    fn encode_string(&self, address: &[u8]) -> Result<Vec<u8>>;
}

/// The bytes that upstream asks `fread()` for at a time.
pub(crate) const READ_LENGTH: usize = 16372;

/// The whole of a stream (`stream_get_contents()`, `fread()` loops), a
/// read error as a `RuntimeException`.
pub(crate) fn read_all(stream: &mut dyn Read) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    crate::stream::read_to_eof(stream, &mut bytes).map_err(|_| {
        crate::exception::Error::new(
            crate::exception::Class::Runtime,
            "Unable to read the content stream.",
        )
    })?;
    Ok(bytes)
}
