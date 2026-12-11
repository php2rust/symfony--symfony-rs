//! The `Console\Descriptor` namespace: the descriptions of routes (and,
//! upstream, of the container and the event dispatcher) in the `txt`,
//! `json`, `xml` and `md` formats.
//!
//! Upstream: none

#[expect(clippy::module_inception, reason = "upstream's class name")]
pub mod descriptor;
pub mod json_descriptor;
pub mod markdown_descriptor;
pub mod text_descriptor;
pub mod xml_descriptor;
