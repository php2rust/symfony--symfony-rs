//! Port of Symfony\Bundle\FrameworkBundle\Routing\*.php: the router of a
//! `FrameworkBundle` application, its loader and its matcher.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Routing/AttributeRouteControllerLoader.php Routing/Router.php Routing/DelegatingLoader.php Routing/RedirectableCompiledUrlMatcher.php

pub mod as_routing_condition_service;
pub mod attribute_route_controller_loader;
pub mod delegating_loader;
pub mod redirectable_compiled_url_matcher;
pub mod request_context_resetter;
pub mod route_loader_interface;
pub mod router;
pub mod router_object;
pub mod run_time;

pub use attribute_route_controller_loader::AttributeRouteControllerLoader;
pub use delegating_loader::DelegatingLoader;
pub use redirectable_compiled_url_matcher::RedirectableCompiledUrlMatcher;
pub use router::{Router, RouterContainer};
pub use router_object::RouterObject;
pub use run_time::register_classes;
