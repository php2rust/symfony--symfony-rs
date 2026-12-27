//! The `Routing` namespace: [`route_loader_interface`], and the classes
//! that 8.2 moved to the Routing component, under their old path
//! ([`crate::moved_classes`]).
//!
//! Upstream: none

pub mod route_loader_interface;

pub use symfony_routing::attribute::AsRoutingConditionService;
pub use symfony_routing::dependency_injection::router_object::RouterObject;
pub use symfony_routing::dependency_injection::{RequestContextResetter, Router};
pub use symfony_routing::loader::{AttributeRouteControllerLoader, DelegatingLoader};
pub use symfony_routing::redirectable_compiled_url_matcher::RedirectableCompiledUrlMatcher;
