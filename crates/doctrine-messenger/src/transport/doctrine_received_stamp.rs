//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Transport\DoctrineReceivedStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-messenger Transport/DoctrineReceivedStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface};

/// The id of the row a message was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctrineReceivedStamp {
    id: String,
}

impl DoctrineReceivedStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Transport\\DoctrineReceivedStamp";

    /// `new DoctrineReceivedStamp($id)`.
    pub fn new(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    /// `getId()`.
    pub fn get_id(&self) -> &str {
        &self.id
    }
}

impl PhpObject for DoctrineReceivedStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0id", Self::CLASS),
            Value::from(self.id.as_str()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for DoctrineReceivedStamp {}
