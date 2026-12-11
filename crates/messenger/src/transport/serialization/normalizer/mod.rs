//! The normalizers the Symfony Serializer transport serializer adds.
//!
//! Upstream: none

mod flatten_exception_normalizer;

pub use flatten_exception_normalizer::FlattenExceptionNormalizer;
