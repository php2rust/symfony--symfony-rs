//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\AmpSqlReceivedStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/AmpSqlReceivedStamp.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_messenger::stamp::{NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface};

/// The id of the row a message was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct AmpSqlReceivedStamp {
    id: Value,
}

impl AmpSqlReceivedStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmpSql\\Transport\\AmpSqlReceivedStamp";

    /// `new AmpSqlReceivedStamp($id)`: an int, or a string of digits.
    #[must_use]
    pub const fn new(id: Value) -> Self {
        Self { id }
    }

    /// `getId()`.
    #[must_use]
    pub const fn get_id(&self) -> &Value {
        &self.id
    }
}

impl PhpObject for AmpSqlReceivedStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(format!("\0{}\0id", Self::CLASS), self.id.clone());
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for AmpSqlReceivedStamp {}
