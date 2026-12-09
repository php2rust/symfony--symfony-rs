//! Port of the symfony/var-exporter component: `VarExporter::export()` of
//! values that hold no objects (scalars and arrays), the part
//! symfony/asset-mapper uses to write `importmap.php`. See README.md for
//! the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeExample;

pub mod internal;
mod var_exporter;

pub use var_exporter::{Error, VarExporter};
