//! Port of Symfony\Bundle\FrameworkBundle\Routing\RouteLoaderInterface.php:
//! the marker of a service that loads routes. `FrameworkBundle`
//! autoconfigures a service of this interface with the
//! `routing.route_loader` tag, so the `service` route loader can call it.
//! Deprecated since 8.2: use the `#[AsRouteLoader]` attribute.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Routing/RouteLoaderInterface.php

use symfony_deprecation_contracts::trigger_deprecation;
use symfony_routing::attribute::AsRouteLoader;

/// `RouteLoaderInterface::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Routing\\RouteLoaderInterface";

/// What the first use of the deprecated interface reports.
pub fn trigger_interface_deprecation() {
    trigger_deprecation(
        b"symfony/framework-bundle",
        b"8.2",
        format!(
            "The \"{CLASS}\" interface is deprecated, use the \"#[{}]\" attribute instead.",
            AsRouteLoader::CLASS
        )
        .as_bytes(),
    );
}

/// The tag of its services.
pub const TAG: &str = "routing.route_loader";

/// `RouteLoaderInterface`: a route loader service. It has no methods.
pub trait RouteLoaderInterface {}
