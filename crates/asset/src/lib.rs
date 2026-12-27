//! Port of the symfony/asset component. See README.md for the contract.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "dependency-injection")]
pub mod bundle;
pub mod context;
pub mod exception;
mod package;
mod packages;
mod path_package;
mod php;
pub mod service_object;
mod url_package;
pub mod version_strategy;

pub use exception::{Class, Error, Result};
pub use package::{Package, PackageInterface};
pub use packages::Packages;
pub use path_package::PathPackage;
pub use url_package::UrlPackage;
