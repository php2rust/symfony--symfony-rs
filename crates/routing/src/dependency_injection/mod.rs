//! The routing component's container integration (`DependencyInjection/`).
//!
//! Upstream: none

mod add_expression_language_providers_pass;
mod localized_routes_pass;
pub mod request_context_resetter;
pub mod router;
pub mod router_object;
mod routing_controller_pass;
mod routing_resolver_pass;
pub mod services;

pub use add_expression_language_providers_pass::AddExpressionLanguageProvidersPass;
pub use localized_routes_pass::LocalizedRoutesPass;
pub use request_context_resetter::RequestContextResetter;
pub use router::Router;
pub use routing_controller_pass::RoutingControllerPass;
pub use routing_resolver_pass::RoutingResolverPass;
pub use services::register_classes;
