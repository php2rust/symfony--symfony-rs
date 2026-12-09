//! `ImportMap\Resolver\*`: how remote packages are resolved and
//! downloaded.
//!
//! Upstream: none

mod js_delivr_esm_resolver;
mod package_resolver_interface;
mod resolved_import_map_package;

pub use js_delivr_esm_resolver::{
    IMPORT_REGEX, JsDelivrEsmResolver, URL_PATTERN_DIST, URL_PATTERN_DIST_CSS,
    URL_PATTERN_ENTRYPOINT, URL_PATTERN_VERSION,
};
pub use package_resolver_interface::{
    DownloadedPackage, PackageResolverInterface, ProgressCallback,
};
pub use resolved_import_map_package::ResolvedImportMapPackage;
