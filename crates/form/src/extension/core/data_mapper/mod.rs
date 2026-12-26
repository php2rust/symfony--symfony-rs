//! The data mappers of compound forms.
//!
//! Upstream: none

pub mod checkbox_list_mapper;
pub mod constructor_mapper;
#[expect(
    clippy::module_inception,
    reason = "upstream's Extension/Core/DataMapper/DataMapper.php"
)]
pub mod data_mapper;
pub mod radio_list_mapper;

pub use checkbox_list_mapper::CheckboxListMapper;
pub use data_mapper::DataMapper;
pub use radio_list_mapper::RadioListMapper;
