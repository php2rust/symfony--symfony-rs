//! Port of symfony/notifier Transport/AbstractTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/AbstractTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::dsn::Dsn;
use crate::{Error, Result};

/// The state of `abstract class AbstractTransportFactory`: a factory holds
/// it and gives its supported schemes.
#[derive(Clone, Default)]
pub struct AbstractTransportFactory {
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    #[cfg(feature = "http-client")]
    client: Option<super::SharedHttpClient>,
}

impl std::fmt::Debug for AbstractTransportFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut f = f.debug_struct("AbstractTransportFactory");
        f.field("dispatcher", &self.dispatcher.is_some());
        #[cfg(feature = "http-client")]
        f.field("client", &self.client.is_some());
        f.finish()
    }
}

impl AbstractTransportFactory {
    /// `__construct($dispatcher, $client)`.
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Self {
        Self {
            dispatcher,
            #[cfg(feature = "http-client")]
            client: None,
        }
    }

    /// `__construct($dispatcher, $client)`.
    #[cfg(feature = "http-client")]
    #[must_use]
    pub fn with_client(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<super::SharedHttpClient>,
    ) -> Self {
        Self { dispatcher, client }
    }

    /// `$this->client`.
    #[cfg(feature = "http-client")]
    pub fn client(&self) -> Option<&super::SharedHttpClient> {
        self.client.as_ref()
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

    /// `getSsl($dsn)`: the `ssl` option, `None` when it is not set.
    pub fn get_ssl(dsn: &Dsn) -> Option<bool> {
        (!dsn.get_option("ssl", Value::Null).is_null())
            .then(|| dsn.get_boolean_option("ssl", false))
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
