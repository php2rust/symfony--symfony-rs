//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Stamp\MongoDbReceivedStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Stamp/MongoDbReceivedStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface};

/// The id of the document a message was read from, and its queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MongoDbReceivedStamp {
    id: String,
    queue_name: Option<String>,
}

impl MongoDbReceivedStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Stamp\\MongoDbReceivedStamp";

    /// `new MongoDbReceivedStamp($id, $queueName)`.
    pub fn new(id: impl Into<String>, queue_name: Option<String>) -> Self {
        Self {
            id: id.into(),
            queue_name,
        }
    }

    /// `getId()`.
    #[must_use]
    pub fn get_id(&self) -> &str {
        &self.id
    }

    /// `getQueueName()`: the queue the message was claimed from, which can
    /// differ from the transport's own queue when a worker listens to
    /// several queues.
    #[must_use]
    pub fn get_queue_name(&self) -> Option<&str> {
        self.queue_name.as_deref()
    }
}

impl PhpObject for MongoDbReceivedStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        [
            (
                format!("\0{}\0id", Self::CLASS),
                Value::from(self.id.as_str()),
            ),
            (
                format!("\0{}\0queueName", Self::CLASS),
                self.queue_name.as_deref().map_or(Value::Null, Value::from),
            ),
        ]
        .into_iter()
        .collect()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for MongoDbReceivedStamp {}
