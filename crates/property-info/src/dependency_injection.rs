//! The compiler passes (feature `dependency-injection`).
//!
//! Upstream: none

mod property_info_constructor_pass;
mod property_info_pass;

pub use property_info_constructor_pass::PropertyInfoConstructorPass;
pub use property_info_pass::PropertyInfoPass;
