//! The routing component's container integration (`DependencyInjection/`).
//!
//! Upstream: none

mod add_expression_language_providers_pass;
mod routing_controller_pass;
mod routing_resolver_pass;

pub use add_expression_language_providers_pass::AddExpressionLanguageProvidersPass;
pub use routing_controller_pass::RoutingControllerPass;
pub use routing_resolver_pass::RoutingResolverPass;
