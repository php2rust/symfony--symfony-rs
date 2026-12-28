//! Port of Attribute/AsSchedule.php: the schedule a provider service
//! gives.
//!
//! Upstream: symfony/scheduler Attribute/AsSchedule.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::{Promoted, construct};

/// `#[AsSchedule(name: 'default')]`.
#[derive(Debug, Clone)]
pub struct AsSchedule {
    properties: PhpArray,
}

impl AsSchedule {
    /// `AsSchedule::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Attribute\\AsSchedule";

    /// `new AsSchedule(...$arguments)`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` or `TypeError` for arguments the constructor refuses.
    pub fn new(arguments: &PhpArray) -> Result<Self, Thrown> {
        let parameters = [Promoted {
            name: "name",
            ty: "string",
            default: Some(Value::from("default")),
        }];
        Ok(Self {
            properties: construct(Self::CLASS, &parameters, arguments)?,
        })
    }

    /// `$name`.
    pub fn name(&self) -> String {
        self.properties
            .get(&"name".into())
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }
}

impl PhpObject for AsSchedule {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.properties.clone()
    }
}
