//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsXrayTraceHeaderStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amazon-sqs-messenger Transport/AmazonSqsXrayTraceHeaderStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use symfony_messenger::stamp::{
    NON_SENDABLE_STAMP_INTERFACE, SENDER_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface,
};

use super::sender_stamps::string;

/// The AWS X-Ray trace header to send with a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmazonSqsXrayTraceHeaderStamp {
    trace_id: String,
}

impl AmazonSqsXrayTraceHeaderStamp {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsXrayTraceHeaderStamp";

    /// `new AmazonSqsXrayTraceHeaderStamp(...)`.
    #[must_use]
    pub fn new(trace_id: impl Into<String>) -> Self {
        Self {
            trace_id: trace_id.into(),
        }
    }

    /// `getTraceId()`.
    #[must_use]
    pub fn get_trace_id(&self) -> &str {
        &self.trace_id
    }

    /// What `unserialize()` makes of the properties.
    pub(crate) fn from_properties(properties: &PhpArray) -> Result<Self, Thrown> {
        string(properties, Self::CLASS, "traceId").map(Self::new)
    }
}

impl PhpObject for AmazonSqsXrayTraceHeaderStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0traceId", Self::CLASS),
            Value::from(self.trace_id.as_str()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS
            || class == STAMP_INTERFACE
            || class == NON_SENDABLE_STAMP_INTERFACE
            || class == SENDER_STAMP_INTERFACE
    }
}

impl StampInterface for AmazonSqsXrayTraceHeaderStamp {}
