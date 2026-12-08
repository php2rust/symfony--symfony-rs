//! symfony/framework-bundle's `Kernel` namespace.
//!
//! Upstream: none

pub mod micro_kernel_trait;

pub use micro_kernel_trait::{MicroAppKernel, MicroKernel, MicroKernelSubclass, micro};
