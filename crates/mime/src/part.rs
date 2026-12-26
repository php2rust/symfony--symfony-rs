//! Port of Symfony\Component\Mime\Part\AbstractPart: the closed set of
//! part classes as the [`Part`] enum. `toIterable()` and
//! `bodyToIterable()` give the list of chunks PHP's generators yield.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/AbstractPart.php

mod abstract_multipart_part;
mod data_part;
mod file;
mod message_part;
pub mod multipart;
mod pgp_part;
mod smime_part;
mod text_part;

pub(crate) use abstract_multipart_part::ensure_content_id;
pub use abstract_multipart_part::{Multipart, MultipartPart};
pub use data_part::DataPart;
pub use file::File;
pub use message_part::MessagePart;
pub use pgp_part::{Pgp, PgpPart};
pub use smime_part::SMimePart;
pub use text_part::{Body, SharedContentEncoder, TextPart};

use crate::exception::{Class, Error, Result};
use crate::header::{HeaderBody, HeaderType, Headers};

/// `AbstractPart::setContentTypeParameter()` on the part classes.
macro_rules! content_type_parameter {
    ($($ty:ty),*) => {$(
        impl $ty {
            /// `setContentTypeParameter($name, $value)`: a parameter of the
            /// `Content-Type` header, such as `method` for `text/calendar`.
            pub fn set_content_type_parameter(
                &mut self,
                name: &str,
                value: impl AsRef<[u8]>,
            ) -> Result<&mut Self> {
                let content_type =
                    format!("{}/{}", self.get_media_type(), self.get_media_subtype());
                let headers = self.get_headers_mut();
                if !headers.has("Content-Type") {
                    headers.set_header_body(
                        HeaderType::Parameterized,
                        "Content-Type",
                        HeaderBody::Text(content_type.into_bytes()),
                    )?;
                }
                headers.set_header_parameter("Content-Type", name, Some(value.as_ref()))?;
                Ok(self)
            }
        }
    )*};
}

content_type_parameter!(
    Part,
    TextPart,
    DataPart,
    MessagePart,
    SMimePart,
    PgpPart,
    MultipartPart
);

/// `random_bytes($length)`.
pub(crate) fn random_bytes(length: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; length];
    getrandom::fill(&mut bytes).map_err(|e| Error::new(Class::Runtime, e.to_string()))?;
    Ok(bytes)
}

const HEX: &[u8; 16] = b"0123456789abcdef";

/// `bin2hex(random_bytes($length))`.
pub(crate) fn random_hex(length: usize) -> Result<String> {
    let bytes = random_bytes(length)?;
    let mut hex = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        hex.push(char::from(HEX[usize::from(b >> 4)]));
        hex.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    Ok(hex)
}

/// A part (`AbstractPart`): one of the part classes.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(TextPart),
    Data(DataPart),
    Message(MessagePart),
    SMime(SMimePart),
    Pgp(PgpPart),
    Multipart(MultipartPart),
}

impl Part {
    /// The PHP class.
    pub fn class(&self) -> &'static str {
        match self {
            Self::Text(_) => TextPart::CLASS,
            Self::Data(_) => DataPart::CLASS,
            Self::Message(_) => MessagePart::CLASS,
            Self::SMime(_) => SMimePart::CLASS,
            Self::Pgp(p) => p.class(),
            Self::Multipart(p) => p.class(),
        }
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &Headers {
        match self {
            Self::Text(p) => p.get_headers(),
            Self::Data(p) => p.get_headers(),
            Self::Message(p) => p.get_headers(),
            Self::SMime(p) => p.get_headers(),
            Self::Pgp(p) => p.get_headers(),
            Self::Multipart(p) => p.get_headers(),
        }
    }

    /// `getHeaders()`, to change them.
    pub fn get_headers_mut(&mut self) -> &mut Headers {
        match self {
            Self::Text(p) => p.get_headers_mut(),
            Self::Data(p) => p.get_headers_mut(),
            Self::Message(p) => p.get_headers_mut(),
            Self::SMime(p) => p.get_headers_mut(),
            Self::Pgp(p) => p.get_headers_mut(),
            Self::Multipart(p) => p.get_headers_mut(),
        }
    }

    /// `getMediaType()`.
    pub fn get_media_type(&self) -> &str {
        match self {
            Self::Text(p) => p.get_media_type(),
            Self::Data(p) => p.get_media_type(),
            Self::Message(p) => p.get_media_type(),
            Self::SMime(p) => p.get_media_type(),
            Self::Pgp(p) => p.get_media_type(),
            Self::Multipart(p) => p.get_media_type(),
        }
    }

    /// `getMediaSubtype()`.
    pub fn get_media_subtype(&self) -> &str {
        match self {
            Self::Text(p) => p.get_media_subtype(),
            Self::Data(p) => p.get_media_subtype(),
            Self::Message(p) => p.get_media_subtype(),
            Self::SMime(p) => p.get_media_subtype(),
            Self::Pgp(p) => p.get_media_subtype(),
            Self::Multipart(p) => p.get_media_subtype(),
        }
    }

    /// `getPreparedHeaders()`.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        match self {
            Self::Text(p) => p.get_prepared_headers(),
            Self::Data(p) => p.get_prepared_headers(),
            Self::Message(p) => p.get_prepared_headers(),
            Self::SMime(p) => p.get_prepared_headers(),
            Self::Pgp(p) => p.get_prepared_headers(),
            Self::Multipart(p) => p.get_prepared_headers(),
        }
    }

    /// `bodyToString()`.
    pub fn body_to_string(&self) -> Result<Vec<u8>> {
        match self {
            Self::Text(p) => p.body_to_string(),
            Self::Data(p) => p.body_to_string(),
            Self::Message(p) => p.body_to_string(),
            Self::SMime(p) => Ok(p.body_to_string()),
            Self::Pgp(p) => Ok(p.body_to_string()),
            Self::Multipart(p) => p.body_to_string(),
        }
    }

    /// `bodyToIterable()`.
    pub fn body_to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        match self {
            Self::Text(p) => p.body_to_iterable(),
            Self::Data(p) => p.body_to_iterable(),
            Self::Message(p) => p.body_to_iterable(),
            Self::SMime(p) => Ok(p.body_to_iterable()),
            Self::Pgp(p) => Ok(p.body_to_iterable()),
            Self::Multipart(p) => p.body_to_iterable(),
        }
    }

    /// `toString()`: the prepared headers, CRLF and the body.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        match self {
            Self::Text(p) => p.to_string(),
            Self::Data(p) => p.to_string(),
            Self::Message(p) => p.to_string(),
            Self::SMime(p) => p.to_string(),
            Self::Pgp(p) => p.to_string(),
            Self::Multipart(p) => p.to_string(),
        }
    }

    /// `toIterable()`.
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        match self {
            Self::Text(p) => p.to_iterable(),
            Self::Data(p) => p.to_iterable(),
            Self::Message(p) => p.to_iterable(),
            Self::SMime(p) => p.to_iterable(),
            Self::Pgp(p) => p.to_iterable(),
            Self::Multipart(p) => p.to_iterable(),
        }
    }

    /// `asDebugString()`.
    pub fn as_debug_string(&self) -> Result<String> {
        match self {
            Self::Text(p) => Ok(p.as_debug_string()),
            Self::Data(p) => Ok(p.as_debug_string()),
            Self::Message(p) => Ok(p.as_debug_string()),
            Self::SMime(p) => Ok(p.as_debug_string()),
            Self::Pgp(p) => Ok(p.as_debug_string()),
            Self::Multipart(p) => p.as_debug_string(),
        }
    }
}

macro_rules! from_part {
    ($($variant:ident($ty:ident)),*) => {$(
        impl From<$ty> for Part {
            fn from(part: $ty) -> Self {
                Self::$variant(part)
            }
        }
    )*};
}

from_part!(
    Text(TextPart),
    Data(DataPart),
    Message(MessagePart),
    SMime(SMimePart),
    Pgp(PgpPart),
    Multipart(MultipartPart)
);
