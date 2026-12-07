//! The Bundle namespace: `HttpKernel`'s bundles, on the `DependencyInjection`
//! component's.
//!
//! Upstream: none

pub mod abstract_bundle;
#[expect(clippy::module_inception, reason = "upstream's Bundle/Bundle.php")]
pub mod bundle;
pub mod bundle_adapter;
pub mod bundle_interface;

pub use abstract_bundle::AbstractBundle;
pub use bundle::{Bundle, BundleSubclass};
pub use bundle_adapter::BundleAdapter;
pub use bundle_interface::{BUNDLE_INTERFACE, BundleInterface};
