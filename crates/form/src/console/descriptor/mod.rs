//! The `debug:form` descriptors: text and JSON.
//!
//! Upstream: none

#[expect(
    clippy::module_inception,
    reason = "the module is the port of Descriptor.php, as in upstream's Console/Descriptor/"
)]
pub mod descriptor;
pub mod json_descriptor;
pub mod text_descriptor;

pub use descriptor::{Describable, DescribeOptions, DescriptorInterface};
pub use json_descriptor::JsonDescriptor;
pub use text_descriptor::TextDescriptor;
