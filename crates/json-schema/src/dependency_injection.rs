//! The compiler pass of the bundle (feature `dependency-injection`).
//!
//! Upstream: none

mod serializer_default_context_pass;

pub use serializer_default_context_pass::SerializerDefaultContextPass;
