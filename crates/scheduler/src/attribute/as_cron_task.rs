//! Port of Attribute/AsCronTask.php: a service (or one of its methods)
//! as a task that a cron expression schedules.
//!
//! Upstream: symfony/scheduler Attribute/AsCronTask.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::{Promoted, construct};

/// `#[AsCronTask(expression: ..., ...)]`.
#[derive(Debug, Clone)]
pub struct AsCronTask {
    properties: PhpArray,
}

impl AsCronTask {
    /// `AsCronTask::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Attribute\\AsCronTask";

    /// `new AsCronTask(...$arguments)`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` or `TypeError` for arguments the constructor refuses.
    pub fn new(arguments: &PhpArray) -> Result<Self, Thrown> {
        let parameters = [
            Promoted {
                name: "expression",
                ty: "string",
                default: None,
            },
            Promoted {
                name: "timezone",
                ty: "?string",
                default: Some(Value::Null),
            },
            Promoted {
                name: "jitter",
                ty: "?int",
                default: Some(Value::Null),
            },
            Promoted {
                name: "arguments",
                ty: "array|string|null",
                default: Some(Value::Null),
            },
            Promoted {
                name: "schedule",
                ty: "string",
                default: Some(Value::from("default")),
            },
            Promoted {
                name: "method",
                ty: "?string",
                default: Some(Value::Null),
            },
            Promoted {
                name: "transports",
                ty: "array|string|null",
                default: Some(Value::Null),
            },
            Promoted {
                name: "env",
                ty: "array|string",
                default: Some(Value::Array(PhpArray::new())),
            },
            Promoted {
                name: "stamps",
                ty: "array|string",
                default: Some(Value::Array(PhpArray::new())),
            },
        ];
        Ok(Self {
            properties: construct(Self::CLASS, &parameters, arguments)?,
        })
    }
}

impl PhpObject for AsCronTask {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.properties.clone()
    }
}
