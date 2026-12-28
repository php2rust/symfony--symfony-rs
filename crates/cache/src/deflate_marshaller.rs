//! Port of Symfony\Component\Cache\Marshaller\DeflateMarshaller.php:
//! compresses the values another marshaller gives with `gzdeflate()` (a
//! raw deflate stream, zlib's default level), and inflates them before
//! that marshaller reads them; a value that does not inflate is read as
//! it is. The compressed bytes may differ from PHP's zlib, but each side
//! inflates the other's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Marshaller/DeflateMarshaller.php

use std::io::{Read as _, Write as _};
use std::sync::Arc;

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use php2rs_compatibility_tools::value::{PhpString, Value};
use psr_cache::Throwable;

use crate::marshaller::{Marshalled, MarshallerInterface, PhpException};

/// `class DeflateMarshaller`.
#[derive(Debug, Clone)]
pub struct DeflateMarshaller {
    marshaller: Arc<dyn MarshallerInterface>,
}

impl DeflateMarshaller {
    /// `new DeflateMarshaller($marshaller)`. The zlib functions are always
    /// there, so upstream's `CacheException` for a missing extension is
    /// never thrown.
    pub fn new(marshaller: Arc<dyn MarshallerInterface>) -> Self {
        Self { marshaller }
    }
}

/// `gzdeflate($data)`.
///
/// # Errors
///
/// A write error of the encoder (none for a memory buffer).
pub fn gzdeflate(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    encoder.finish()
}

/// `@gzinflate($data)`: `None` where PHP returns `false`.
pub fn gzinflate(data: &[u8]) -> Option<Vec<u8>> {
    let mut inflated = Vec::new();
    DeflateDecoder::new(data)
        .read_to_end(&mut inflated)
        .ok()
        .map(|_| inflated)
}

impl MarshallerInterface for DeflateMarshaller {
    fn marshall(&self, values: &[(Vec<u8>, Value)]) -> Result<Marshalled, Throwable> {
        let (values, failed) = self.marshaller.marshall(values)?;
        let mut deflated = Vec::with_capacity(values.len());
        for (id, value) in values {
            let data = gzdeflate(value.as_bytes())
                .map_err(|e| PhpException::thrown("ErrorException", e.to_string()))?;
            deflated.push((id, PhpString::from(data)));
        }
        Ok((deflated, failed))
    }

    fn unmarshall(&self, value: &[u8]) -> Result<Value, Throwable> {
        match gzinflate(value) {
            Some(inflated) => self.marshaller.unmarshall(&inflated),
            None => self.marshaller.unmarshall(value),
        }
    }
}
