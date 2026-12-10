//! `Symfony\Component\Console\Descriptor`.
//!
//! Upstream: none

pub mod application_description;
#[allow(clippy::module_inception)]
pub mod descriptor;
pub mod json_descriptor;
pub mod markdown_descriptor;
pub mod re_structured_text_descriptor;
pub mod text_descriptor;
pub mod xml_descriptor;
pub mod xml_writer;
