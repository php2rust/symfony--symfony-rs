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
pub mod dom;
pub mod dumper;
pub mod exception;
pub mod exception_object;
pub mod ext;
pub mod functions;
#[cfg(feature = "intl")]
pub mod intl_objects;
pub mod reflection;
pub mod reflection_objects;
pub mod server;
pub mod test;
pub mod var_dumper;
pub mod xml_reader;

pub use cloner::abstract_cloner::{CasterFn, ClonerInterface, caster};
pub use cloner::data::Data;
pub use cloner::stub::{Kind, Stub, StubObject};
pub use cloner::var_cloner::VarCloner;
pub use dumper::abstract_dumper::{DataDumperInterface, Output};
pub use dumper::cli_dumper::CliDumper;
pub use dumper::html_dumper::HtmlDumper;

/// `(string) $value`; an object that cannot be a string gives `""`.
pub(crate) fn string(
    value: &php2rs_compatibility_tools::value::Value,
) -> php2rs_compatibility_tools::value::PhpString {
    php2rs_compatibility_tools::value::ops::to_string(value).unwrap_or_default()
}
