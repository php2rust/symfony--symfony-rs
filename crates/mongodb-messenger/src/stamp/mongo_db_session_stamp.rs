//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Stamp\MongoDbSessionStamp.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Stamp/MongoDbSessionStamp.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};
use symfony_messenger::stamp::{NON_SENDABLE_STAMP_INTERFACE, STAMP_INTERFACE, StampInterface};
use symfony_php_mongodb::Session;

/// Sends a message inside a MongoDB transaction, by passing the session in
/// which the transaction takes place.
#[derive(Debug, Clone)]
pub struct MongoDbSessionStamp {
    session: Arc<Session>,
}

impl MongoDbSessionStamp {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Stamp\\MongoDbSessionStamp";

    /// `new MongoDbSessionStamp($session)`.
    #[must_use]
    pub const fn new(session: Arc<Session>) -> Self {
        Self { session }
    }

    /// `getSession()`.
    #[must_use]
    pub const fn get_session(&self) -> &Arc<Session> {
        &self.session
    }
}

impl PhpObject for MongoDbSessionStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class == Self::CLASS || class == STAMP_INTERFACE || class == NON_SENDABLE_STAMP_INTERFACE
    }
}

impl StampInterface for MongoDbSessionStamp {}
