//! `TwigBundle`'s compiler passes (`DependencyInjection/Compiler/`).
//!
//! Upstream: none

mod attribute_extension_pass;
mod extension_pass;
mod lazy_extension_pass;
mod runtime_loader_pass;
mod safe_class_pass;
mod twig_environment_pass;
mod twig_loader_pass;

pub use attribute_extension_pass::AttributeExtensionPass;
pub use extension_pass::ExtensionPass;
pub use lazy_extension_pass::LazyExtensionPass;
pub use runtime_loader_pass::RuntimeLoaderPass;
pub use safe_class_pass::SafeClassPass;
pub use twig_environment_pass::TwigEnvironmentPass;
pub use twig_loader_pass::TwigLoaderPass;
