//! The Scaleway webhook request parser.
//!
//! Upstream: none

mod certificate;
mod scaleway_request_parser;

pub use scaleway_request_parser::{CertificateCache, ScalewayRequestParser};
