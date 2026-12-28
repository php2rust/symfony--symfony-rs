//! `BufferedBundleReader`: keeps the last bundles read.
//!
//! Upstream: symfony/intl Data/Bundle/Reader/BufferedBundleReader.php

use php2rs_compatibility_tools::value::Value;

use super::BundleReader;
use crate::Error;
use crate::data::util::ring_buffer::RingBuffer;

/// `BufferedBundleReader`.
#[derive(Debug, Clone)]
pub struct BufferedBundleReader<R> {
    reader: R,
    buffer: RingBuffer<Value>,
}

impl<R: BundleReader> BufferedBundleReader<R> {
    /// `new BufferedBundleReader($reader, $bufferSize)`.
    pub fn new(reader: R, buffer_size: usize) -> Self {
        Self {
            reader,
            buffer: RingBuffer::new(buffer_size),
        }
    }
}

impl<R: BundleReader> BundleReader for BufferedBundleReader<R> {
    fn read(&mut self, path: &str, locale: &str) -> Result<Value, Error> {
        let hash = format!("{path}//{locale}");
        if !self.buffer.contains(&hash) {
            let bundle = self.reader.read(path, locale)?;
            self.buffer.set(&hash, bundle);
        }
        self.buffer.get(&hash)
    }
}
