//! Port of the symfony/var-dumper component: the `VarCloner`, the `Data`
//! it makes, the `Stub` model and the stub casters. See README.md for the
//! contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod caster;
pub mod cloner;
pub mod exception;
pub mod reflection;

pub use cloner::abstract_cloner::{CasterFn, ClonerInterface, caster};
pub use cloner::data::Data;
pub use cloner::stub::{Kind, Stub, StubObject};
pub use cloner::var_cloner::VarCloner;

/// `(string) $value`; an object that cannot be a string gives `""`.
pub(crate) fn string(value: &php_value::Value) -> php_value::PhpString {
    php_value::ops::to_string(value).unwrap_or_default()
}
