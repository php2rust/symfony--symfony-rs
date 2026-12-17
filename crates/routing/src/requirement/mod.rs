//! `Symfony\Component\Routing\Requirement`: the regular-expression
//! constants for route parameters and the requirement made of a backed
//! enum's values.
//!
//! Upstream: none

pub mod enum_requirement;
#[expect(
    clippy::module_inception,
    reason = "the module ports Requirement/Requirement.php, as upstream names it"
)]
pub mod requirement;

pub use enum_requirement::{Cases, EnumRequirement};
pub use requirement::Requirement;
