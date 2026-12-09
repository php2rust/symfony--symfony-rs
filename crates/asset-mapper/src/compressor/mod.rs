//! `Compressor\*`: precompressed copies of public assets.
//!
//! Upstream: none

mod brotli_compressor;
mod chain_compressor;
mod compressor_interface;
mod compressor_trait;
mod gzip_compressor;
mod process;
mod zopfli_compressor;
mod zstandard_compressor;

pub use brotli_compressor::BrotliCompressor;
pub use chain_compressor::ChainCompressor;
pub use compressor_interface::{CompressorInterface, DEFAULT_EXTENSIONS};
pub use compressor_trait::SupportedCompressorInterface;
pub use gzip_compressor::GzipCompressor;
pub use zopfli_compressor::ZopfliCompressor;
pub use zstandard_compressor::ZstandardCompressor;
