//! Port of Symfony\Component\Routing\Attribute\AsRoutingConditionService.php:
//! the attribute of a service that route conditions can use
//! (`service('alias')`). `RouterBundle` gives such a service the tag
//! `routing.condition_service`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Attribute/AsRoutingConditionService.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};

/// `#[AsRoutingConditionService]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsRoutingConditionService {
    /// The alias of the service in routing condition expressions.
    pub alias: Option<String>,
    /// The priority that lets the service replace one with the same alias.
    pub priority: i64,
}

impl AsRoutingConditionService {
    /// `AsRoutingConditionService::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Routing\\Attribute\\AsRoutingConditionService";

    /// `get_object_vars($this)`.
    pub fn to_vars(&self) -> PhpArray {
        php_array![
            "alias" => self.alias.as_deref().map_or(Value::Null, Value::from),
            "priority" => self.priority,
        ]
    }
}
