//! The casters: an object as the array of what a dump shows of it, and
//! the stub objects casters return.
//!
//! Upstream: none

pub mod args_stub;
#[expect(
    clippy::module_inception,
    reason = "Caster.php in the Caster directory"
)]
pub mod caster;
pub mod class_dump_stub;
pub mod class_stub;
pub mod const_stub;
pub mod curl_caster;
pub mod cut_array_stub;
pub mod cut_stub;
pub mod date_caster;
pub mod doctrine_caster;
pub mod dom_caster;
pub mod enum_stub;
pub mod exception_caster;
pub mod frame_stub;
pub mod img_stub;
#[cfg(feature = "intl")]
pub mod intl_caster;
pub mod link_stub;
#[cfg(feature = "openssl")]
pub mod openssl_caster;
pub mod pdo_caster;
pub(crate) mod previous_exception_stub;
pub mod reflection_caster;
pub mod resource_caster;
pub mod scalar_stub;
pub mod spl_caster;
pub mod sqlite_caster;
pub mod stub_caster;
pub mod symfony_caster;
pub mod trace_stub;
pub mod uninitialized_stub;
pub mod virtual_stub;
pub mod xml_reader_caster;
