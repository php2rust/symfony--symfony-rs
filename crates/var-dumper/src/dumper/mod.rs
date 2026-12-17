//! The dumpers: a cloned [`Data`](crate::Data) as text or HTML.
//!
//! Upstream: none

pub mod abstract_dumper;
pub mod cli_dumper;
pub mod context_provider;
pub mod contextualized_dumper;
pub mod html_dumper;
pub mod server_dumper;
