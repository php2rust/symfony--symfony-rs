//! `TwigBundle`'s `DependencyInjection` namespace: the `twig` extension,
//! its configuration tree and the bundle's compiler passes.
//!
//! Upstream: none

pub mod compiler;
pub mod configuration;
pub mod twig_extension;

pub use configuration::Configuration;
pub use twig_extension::TwigExtension;
