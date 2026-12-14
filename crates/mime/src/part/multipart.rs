//! The `Part\Multipart` namespace: `FormDataPart`'s fields (the other
//! subclasses are kinds of [`MultipartPart`](super::MultipartPart)).
//!
//! Upstream: none

pub mod form_data_part;

pub use form_data_part::{FormKey, FormValue};
