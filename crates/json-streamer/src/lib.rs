//! Port of symfony/json-streamer: JSON read from and written to streams,
//! driven by type-info types.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod cache_warmer;
pub mod data_model;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod exception;
mod indistinguishable_types;
pub mod json_stream_reader;
pub mod json_stream_writer;
pub mod mapping;
pub mod php;
pub mod read;
pub mod stream;
pub mod streamer_dumper;
pub mod transformer;
pub mod transformers;
pub mod value_transformer;
pub mod write;

pub use exception::{Class, Error};
pub use json_stream_reader::JsonStreamReader;
pub use json_stream_writer::JsonStreamWriter;

/// A result with this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
