//! Port of symfony/json-streamer: JSON read from and written to streams,
//! driven by type-info types.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod exception;
pub mod read;
pub mod stream;
pub mod transformer;
pub mod value_transformer;

pub use exception::{Class, Error};

/// A result with this crate's [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
