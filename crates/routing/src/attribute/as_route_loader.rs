//! Port of Symfony\Component\Routing\Attribute\AsRouteLoader.php: the
//! attribute of a service that loads routes. `RouterBundle` gives such a
//! service the tag `routing.route_loader`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Attribute/AsRouteLoader.php

/// `#[AsRouteLoader]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AsRouteLoader;

impl AsRouteLoader {
    /// `AsRouteLoader::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Routing\\Attribute\\AsRouteLoader";
}
