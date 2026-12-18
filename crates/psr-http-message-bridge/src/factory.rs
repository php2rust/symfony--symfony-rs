//! The `Factory` namespace.
//!
//! Upstream: none

mod http_foundation_factory;
mod psr_http_factory;
mod uploaded_file;

pub use http_foundation_factory::HttpFoundationFactory;
pub use psr_http_factory::PsrHttpFactory;
pub use uploaded_file::UploadedFile;
