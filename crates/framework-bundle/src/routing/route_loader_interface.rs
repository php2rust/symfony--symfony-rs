//! Port of Symfony\Bundle\FrameworkBundle\Routing\RouteLoaderInterface.php:
//! the marker of a service that loads routes. `FrameworkBundle`
//! autoconfigures a service of this interface with the
//! `routing.route_loader` tag, so the `service` route loader can call it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Routing/RouteLoaderInterface.php

/// `RouteLoaderInterface::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Routing\\RouteLoaderInterface";

/// The tag of its services.
pub const TAG: &str = "routing.route_loader";

/// `RouteLoaderInterface`: a route loader service. It has no methods.
pub trait RouteLoaderInterface {}
