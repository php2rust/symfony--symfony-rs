//! Port of the symfony/var-exporter component: `VarExporter::export()` of
//! values that hold no objects (scalars and arrays), the part
//! symfony/asset-mapper uses to write `importmap.php`, and [`php_file`],
//! which reads such exported data back from a PHP file. See README.md for
//! the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod deep_clone;
pub mod deep_cloner;
pub mod exception;
mod hydrator;
mod instantiator;
pub mod internal;
mod internal_classes;
pub mod php_file;
pub mod throwable;
mod var_exporter;

pub use deep_cloner::DeepCloner;
pub use exception::Exception;
pub use hydrator::{Hydrator, legacy_hydrate};
pub use instantiator::Instantiator;
pub use var_exporter::{Error, VarExporter};
