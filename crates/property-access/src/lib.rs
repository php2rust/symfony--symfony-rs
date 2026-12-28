//! Port of the symfony/property-access component: reads and writes
//! values of object graphs and arrays at property paths such as
//! `children[0].name`.
//!
//! Objects take part through [`php2rs_compatibility_tools::value::PhpObject`]: their class
//! description ([`php2rs_compatibility_tools::value::reflection::ClassInfo`]) tells the accessor
//! which getters, setters, adders, removers and properties they have, as
//! PHP's reflection does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access PropertyAccess.php

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod cache;
#[cfg(feature = "dependency-injection")]
pub mod dependency_injection;
pub mod exception;
mod php;
pub mod property_accessor;
pub mod property_accessor_builder;
pub mod property_path;
pub mod property_path_builder;

pub use exception::{Class, Error};
pub use property_accessor::{PropertyAccessor, PropertyAccessorInterface};
pub use property_accessor_builder::PropertyAccessorBuilder;
pub use property_path::{PropertyPath, PropertyPathInterface, PropertyPathIterator};
pub use property_path_builder::{PathArg, PropertyPathBuilder};

/// `PropertyAccess`: entry point of the component.
#[derive(Debug)]
pub struct PropertyAccess;

impl PropertyAccess {
    /// `createPropertyAccessor()`: an accessor with the default
    /// configuration.
    pub fn create_property_accessor() -> PropertyAccessor {
        Self::create_property_accessor_builder().get_property_accessor()
    }

    /// `createPropertyAccessorBuilder()`.
    pub fn create_property_accessor_builder() -> PropertyAccessorBuilder {
        PropertyAccessorBuilder::new()
    }
}
