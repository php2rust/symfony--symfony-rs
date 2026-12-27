//! The HTTP client's container integration (`DependencyInjection/`):
//! [`HttpClientPass`], and [`register_classes`] for a container that
//! creates it by class.
//!
//! Upstream: none

#[cfg(feature = "cache")]
mod caching_services;
#[cfg(feature = "data-collector")]
pub mod client_services;
mod http_client_pass;
#[cfg(feature = "data-collector")]
pub mod services;

pub use http_client_pass::HttpClientPass;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::compiler::Pass;

/// `CompilerPassInterface::class`.
const COMPILER_PASS_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Compiler\\CompilerPassInterface";

/// Declares to `registry` this namespace's classes as PHP's autoloader
/// finds them: [`HttpClientPass`], whose constructor gives the pass (for
/// `new $class()`, as `FrameworkBundle::build()` creates it).
pub fn register_classes(registry: &mut ClassRegistry) {
    if registry.class(COMPILER_PASS_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(COMPILER_PASS_INTERFACE));
    }
    let mut pass = ClassMetadata::class(HttpClientPass::CLASS)
        .with_interfaces(&[COMPILER_PASS_INTERFACE])
        .with_constructor(|_| Ok(Pass::new(HttpClientPass::new()).to_value()));
    pass.is_final = true;
    registry.add_class(pass);
    #[cfg(feature = "data-collector")]
    services::register_classes(registry);
}
