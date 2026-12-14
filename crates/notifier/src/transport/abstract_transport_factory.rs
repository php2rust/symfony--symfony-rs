//! Port of symfony/notifier Transport/AbstractTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/AbstractTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::dsn::Dsn;
use crate::{Error, Result};

/// The state of `abstract class AbstractTransportFactory`: a factory holds
/// it and gives its supported schemes.
#[derive(Clone, Default)]
pub struct AbstractTransportFactory {
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

impl std::fmt::Debug for AbstractTransportFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbstractTransportFactory")
            .field("dispatcher", &self.dispatcher.is_some())
            .finish()
    }
}

impl AbstractTransportFactory {
    /// `__construct($dispatcher, $client)`.
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Self {
        Self { dispatcher }
    }

    /// `$this->dispatcher`.
    pub fn dispatcher(&self) -> Option<&Arc<dyn EventDispatcherInterface>> {
        self.dispatcher.as_ref()
    }

    /// `supports($dsn)` of a factory whose `getSupportedSchemes()` is
    /// `schemes`.
    pub fn supports(dsn: &Dsn, schemes: &[&str]) -> bool {
        schemes.contains(&dsn.get_scheme())
    }

    /// `getUser($dsn)`.
    ///
    /// # Errors
    ///
    /// `IncompleteDsnException` without a user.
    pub fn get_user(dsn: &Dsn) -> Result<String> {
        dsn.get_user().map(str::to_owned).ok_or_else(|| {
            Error::incomplete_dsn(
                "User is not set.",
                Some(&format!("{}://{}", dsn.get_scheme(), dsn.get_host())),
            )
        })
    }

    /// `getPassword($dsn)`.
    ///
    /// # Errors
    ///
    /// `IncompleteDsnException` without a password.
    pub fn get_password(dsn: &Dsn) -> Result<String> {
        dsn.get_password().map(str::to_owned).ok_or_else(|| {
            Error::incomplete_dsn(
                "Password is not set.",
                Some(&format!("{}://{}", dsn.get_scheme(), dsn.get_host())),
            )
        })
    }
}
