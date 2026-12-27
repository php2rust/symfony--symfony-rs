//! Port of the symfony/object-mapper component: maps an object to another
//! object, as `#[Map]` attributes (or another metadata factory) describe
//! it. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod attribute;
#[cfg(feature = "dependency-injection")]
pub mod bundle;
#[cfg(feature = "dependency-injection")]
pub mod cache_warmer;
pub mod class_hierarchy;
pub mod condition;
pub mod condition_callable_interface;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod exception;
#[cfg(feature = "http-kernel")]
pub mod http_kernel;
pub mod mapping_aware_transform_callable_interface;
pub mod metadata;
pub mod object_mapper;
pub mod object_mapper_aware_interface;
pub mod object_mapper_interface;
pub mod php;
pub mod transform;
pub mod transform_callable_interface;

pub use object_mapper::ObjectMapper;
pub use object_mapper_interface::{ObjectMapperInterface, Target};
