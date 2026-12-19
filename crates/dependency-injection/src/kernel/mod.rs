//! The Kernel namespace: bundles and the kernel that boots them.
//!
//! Upstream: none

pub mod abstract_bundle;
pub mod abstract_kernel;
pub mod bundle_extension;
pub mod bundle_interface;
pub mod container_cache;
pub mod file_locator;
pub mod kernel_interface;
pub mod kernel_trait;
pub mod required_bundle;
pub mod services_bundle;
pub mod services_config;

pub use abstract_bundle::{AbstractBundle, AbstractBundleSubclass};
pub use abstract_kernel::{AbstractKernel, BundleClasses, KernelSubclass};
pub use bundle_extension::BundleExtension;
pub use bundle_interface::{BundleInterface, BundleObject};
pub use container_cache::ContainerCache;
pub use file_locator::FileLocator;
pub use kernel_interface::KernelInterface;
pub use required_bundle::RequiredBundle;
pub use services_bundle::{SERVICES_BUNDLE, ServicesBundle};
