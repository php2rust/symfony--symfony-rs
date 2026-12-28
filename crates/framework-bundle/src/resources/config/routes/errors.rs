//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\routing\errors.php:
//! the route that previews error pages, which an application imports
//! under a prefix (`/_error`) in the `dev` environment.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/routing/errors.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _, RoutingConfigurator};

/// `return static function (RoutingConfigurator $routes): void { ... }`.
pub(super) fn configure(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    let mut defaults = PhpArray::new();
    defaults.insert("_format", Value::from("html"));
    let mut requirements = PhpArray::new();
    requirements.insert("code", Value::from("\\d+"));
    routes
        .add("_preview_error", "/{code}.{_format}")?
        .controller("error_controller::preview")?
        .defaults(&defaults)?
        .requirements(&requirements)?;
    Ok(())
}
