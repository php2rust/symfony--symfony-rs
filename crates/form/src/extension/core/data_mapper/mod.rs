//! The data mappers of compound forms.
//!
//! Upstream: none

#[expect(
    clippy::module_inception,
    reason = "upstream's Extension/Core/DataMapper/DataMapper.php"
)]
pub mod data_mapper;

pub use data_mapper::DataMapper;
