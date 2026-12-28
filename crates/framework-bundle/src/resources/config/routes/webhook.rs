//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\routing\webhook.php:
//! the route of the webhook controller, which an application imports
//! under a prefix (`/webhook`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/routing/webhook.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_routing::loader::configurator::{AddTrait as _, RouteTrait as _, RoutingConfigurator};

/// `return static function (RoutingConfigurator $routes): void { ... }`.
pub(super) fn configure(routes: &RoutingConfigurator) -> Result<(), ConfigError> {
    let mut requirements = PhpArray::new();
    requirements.insert("type", Value::from(".+"));
    routes
        .add("_webhook_controller", "/{type}")?
        .controller("webhook.controller::handle")?
        .requirements(&requirements)?;
    Ok(())
}
