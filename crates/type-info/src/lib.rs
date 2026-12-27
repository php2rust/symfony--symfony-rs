//! Port of the symfony/type-info component: PHP types as values
//! ([`Type`]), built with the factory methods of `TypeFactoryTrait`.
//!
//! Classes, enums and functions that types name are looked up in
//! [`class_table`], where a program declares them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod class_table;
mod exception;
mod php;
mod php_state;
pub mod reflection;
#[cfg(feature = "dependency-injection")]
pub mod services;
pub mod ty;
pub mod type_context;
pub mod type_context_factory;
mod type_identifier;
mod type_mismatch;
pub mod type_resolver;
mod type_value;

pub use exception::{Exception, Unsupported};
pub use ty::{Identifier, IsList, ShapeItem, Traversal, Type};
pub use type_identifier::{TypeIdentifier, ValueError};
pub use type_mismatch::TypeMismatch;
pub use type_value::TypeValue;
