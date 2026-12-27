//! `Symfony\Component\Mailer\Header`: the headers the API transports of
//! the bridges turn into their tags and metadata.
//!
//! Upstream: none

pub mod metadata_header;
pub mod tag_header;
pub mod tracking_header;

pub use metadata_header::MetadataHeader;
pub use tag_header::TagHeader;
pub use tracking_header::TrackingHeader;
