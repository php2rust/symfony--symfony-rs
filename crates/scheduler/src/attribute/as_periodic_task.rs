//! Port of Attribute/AsPeriodicTask.php: a service (or one of its
//! methods) as a task that runs at a frequency.
//!
//! Upstream: symfony/scheduler Attribute/AsPeriodicTask.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::{Promoted, construct};

/// `#[AsPeriodicTask(frequency: ..., ...)]`.
#[derive(Debug, Clone)]
pub struct AsPeriodicTask {
    properties: PhpArray,
}

impl AsPeriodicTask {
    /// `AsPeriodicTask::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Attribute\\AsPeriodicTask";

    /// `new AsPeriodicTask(...$arguments)`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` or `TypeError` for arguments the constructor refuses.
    pub fn new(arguments: &PhpArray) -> Result<Self, Thrown> {
        let parameters = [
            Promoted {
                name: "frequency",
                ty: "string|int",
                default: None,
            },
            Promoted {
                name: "from",
                ty: "?string",
                default: Some(Value::Null),
            },
            Promoted {
                name: "until",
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

impl PhpObject for AsPeriodicTask {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.properties.clone()
    }
}
