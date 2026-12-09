//! `ImportMap\Resolver\*`: how remote packages are resolved and
//! downloaded.
//!
//! Upstream: none

mod package_resolver_interface;
mod resolved_import_map_package;

pub use package_resolver_interface::{
    DownloadedPackage, PackageResolverInterface, ProgressCallback,
};
pub use resolved_import_map_package::ResolvedImportMapPackage;
