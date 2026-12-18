//! Port of Symfony\Bundle\FrameworkBundle\Routing\Attribute\AsRoutingConditionService.php:
//! the attribute that makes a service available to route conditions
//! (`service('alias')`). It is an `#[AutoconfigureTag]`:
//! `parent::__construct('routing.condition_service', ['alias' => $alias,
//! 'priority' => $priority])`, so the object has the `tags` property that
//! `RegisterAutoconfigureAttributesPass` reads.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Routing/Attribute/AsRoutingConditionService.php

use php_value::{PhpArray, Value};
use symfony_dependency_injection::attribute::{AUTOCONFIGURE, AUTOCONFIGURE_TAG};
use symfony_dependency_injection::service_object::ServiceObject;

use super::run_time::{argument, int};

/// `AsRoutingConditionService::class`.
pub const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Routing\\Attribute\\AsRoutingConditionService";

/// The tag the attribute gives.
pub const TAG: &str = "routing.condition_service";

/// `new AsRoutingConditionService($alias, $priority)`.
#[must_use]
pub fn new(arguments: &PhpArray) -> Value {
    let alias = argument(arguments, 0, "alias").unwrap_or(Value::Null);
    let priority = int(arguments, 1, "priority", 0);
    let mut attributes = PhpArray::new();
    attributes.insert("alias", alias);
    attributes.insert("priority", Value::Int(priority));
    let mut tag = PhpArray::new();
    tag.insert(TAG, Value::Array(attributes));
    ServiceObject::new(CLASS)
        .implements(AUTOCONFIGURE_TAG)
        .implements(AUTOCONFIGURE)
        .with_property("tags", Value::Array(PhpArray::list([Value::Array(tag)])))
        .into_value()
}
