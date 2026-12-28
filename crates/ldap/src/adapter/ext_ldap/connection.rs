//! Port of Symfony\Component\Ldap\Adapter\ExtLdap\Connection.php: a
//! connection of the `ext_ldap` adapter, on [`crate::php_ldap`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Adapter/ExtLdap/Connection.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::{DefaultValue, NestedClosure, OptionsResolver};

use super::connection_options::{self, CONSTANTS};
use crate::adapter::abstract_connection;
use crate::adapter::connection_interface::{ConnectionInterface, SaslBind};
use crate::exception::{Class, Error};
use crate::php_ldap::{self, Link};

/// `Connection::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Adapter\\ExtLdap\\Connection";

const LDAP_INVALID_CREDENTIALS: i32 = 0x31;
const LDAP_TIMEOUT: i32 = 0x55;
const LDAP_ALREADY_EXISTS: i32 = 0x44;

const PRECONNECT_OPTIONS: [i64; 4] = [
    php_ldap::OPT_X_TLS_CACERTDIR,
    php_ldap::OPT_X_TLS_CACERTFILE,
    php_ldap::OPT_X_TLS_REQUIRE_CERT,
    0x5001,
];

/// PHP's `default_socket_timeout` ini setting.
const DEFAULT_SOCKET_TIMEOUT: i64 = 60;

#[derive(Debug, Default)]
struct State {
    bound: bool,
    connection: Option<Link>,
}

/// `class Connection extends AbstractConnection`.
#[derive(Debug)]
pub struct Connection {
    config: PhpArray,
    state: Mutex<State>,
}

impl Connection {
    /// `new Connection($config)`.
    ///
    /// # Errors
    ///
    /// What the options resolver throws for the configuration.
    pub fn new(config: &PhpArray) -> Result<Self, Error> {
        let resolver = OptionsResolver::new();
        Self::configure_options(&resolver)?;
        Ok(Self {
            config: resolver.resolve(config)?,
            state: Mutex::new(State::default()),
        })
    }

    /// `$this->config`.
    pub const fn config(&self) -> &PhpArray {
        &self.config
    }

    fn configure_options(resolver: &OptionsResolver) -> Result<(), Error> {
        abstract_connection::configure_options(resolver)?;
        resolver.set_default("debug", false)?;
        resolver.set_allowed_types("debug", "bool")?;
        resolver.set_default("referrals", false)?;
        resolver.set_allowed_types("referrals", "bool")?;
        resolver.set_options(
            "options",
            NestedClosure::new(|options, parent| {
                let names: Vec<String> = CONSTANTS
                    .iter()
                    .map(|(name, _)| name.to_lowercase())
                    .collect();
                options.set_defined(names)?;
                if matches!(parent.offset_get("debug")?, Value::Bool(true)) {
                    options.set_default("debug_level", 7)?;
                }
                if !parent.offset_exists("network_timeout")? {
                    options.set_default("network_timeout", DEFAULT_SOCKET_TIMEOUT)?;
                }
                options.set_defaults([
                    (
                        "protocol_version",
                        DefaultValue::from(parent.offset_get("version")?),
                    ),
                    (
                        "referrals",
                        DefaultValue::from(parent.offset_get("referrals")?),
                    ),
                ])?;
                Ok(())
            }),
        )?;
        Ok(())
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn options(&self) -> Vec<(String, Value)> {
        match self.config.get(&"options".into()) {
            Some(Value::Array(options)) => options
                .iter()
                .map(|(name, value)| {
                    (
                        String::from_utf8_lossy(&name.bytes()).into_owned(),
                        value.clone(),
                    )
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn connection_string(&self) -> String {
        self.config
            .get(&"connection_string".into())
            .and_then(Value::to_php_string)
            .map_or_default(|s| s.to_string_lossy().into_owned())
    }

    /// Runs `f` on the LDAP link, opened by `connect()` when it is not.
    pub(crate) fn with_link<T>(
        &self,
        f: impl FnOnce(&mut Link) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut state = self.state();
        self.connect(&mut state)?;
        let Some(link) = state.connection.as_mut() else {
            return Err(Error::new(Class::Ldap, "The LDAP connection is closed."));
        };
        f(link)
    }

    /// `setOption($name, $value)`.
    ///
    /// # Errors
    ///
    /// `LdapException` for an unknown option or a value the library
    /// refuses.
    pub fn set_option(&self, name: &str, value: Value) -> Result<(), Error> {
        let mut state = self.state();
        Self::set_option_on(&mut state, name, value)
    }

    fn set_option_on(state: &mut State, name: &str, value: Value) -> Result<(), Error> {
        let option = connection_options::get_option(name)?;
        let shown = value
            .to_php_string()
            .map_or_else(|| "Array".to_owned(), |s| s.to_string_lossy().into_owned());
        let set = state
            .connection
            .as_mut()
            .is_some_and(|link| link.set_option(option, value));
        if !set {
            return Err(Error::new(
                Class::Ldap,
                format!("Could not set value \"{shown}\" for option \"{name}\"."),
            ));
        }
        Ok(())
    }

    /// `getOption($name)`.
    ///
    /// # Errors
    ///
    /// `LdapException` for an unknown option or one the library does not
    /// give.
    pub fn get_option(&self, name: &str) -> Result<Value, Error> {
        let option = connection_options::get_option(name)?;
        self.state()
            .connection
            .as_ref()
            .and_then(|link| link.get_option(option))
            .ok_or_else(|| {
                Error::new(
                    Class::Ldap,
                    format!("Could not retrieve value for option \"{name}\"."),
                )
            })
    }

    fn connect(&self, state: &mut State) -> Result<(), Error> {
        if state.connection.is_some() {
            return Ok(());
        }
        let connection_string = self.connection_string();
        let Some(link) = Link::connect(&connection_string) else {
            return Err(Error::new(
                Class::Ldap,
                format!("Invalid connection string: {connection_string}"),
            ));
        };
        state.connection = Some(link);
        // The C library keeps the options set before the connection for
        // the connections it opens; the link here opens lazily, so the
        // pre-connect options go first.
        let options = self.options();
        let preconnect = |name: &str| {
            connection_options::get_option(name).is_ok_and(|o| PRECONNECT_OPTIONS.contains(&o))
        };
        for (name, value) in options.iter().filter(|(n, _)| preconnect(n)) {
            Self::set_option_on(state, name, value.clone())?;
        }
        for (name, value) in options.iter().filter(|(n, _)| !preconnect(n)) {
            Self::set_option_on(state, name, value.clone())?;
        }
        let tls = matches!(
            self.config.get(&"encryption".into()),
            Some(Value::String(s)) if s.as_bytes() == b"tls"
        );
        if tls
            && let Some(link) = state.connection.as_mut()
            && !link.start_tls()
        {
            return Err(Error::new(
                Class::Ldap,
                format!("Could not initiate TLS connection: {}", link.error()),
            ));
        }
        Ok(())
    }

    fn bind_error(link: &Link) -> Error {
        let error = link.error();
        match link.errno() {
            LDAP_INVALID_CREDENTIALS => Error::new(Class::InvalidCredentials, error),
            LDAP_TIMEOUT => Error::new(Class::ConnectionTimeout, error),
            LDAP_ALREADY_EXISTS => Error::new(Class::AlreadyExists, error),
            _ => Error::new(Class::Connection, format!("{error} {}", link.diagnostic())),
        }
    }

    /// `__serialize()`.
    ///
    /// # Errors
    ///
    /// Always: a connection cannot be serialized.
    #[expect(
        clippy::unused_self,
        reason = "upstream's __serialize() is an instance method"
    )]
    pub fn serialize(&self) -> Result<PhpArray, Error> {
        Err(Error::php(
            "BadMethodCallException",
            &["LogicException", "Exception", "Throwable"],
            format!("Cannot serialize {CLASS}"),
        ))
    }

    fn disconnect(&self) {
        let mut state = self.state();
        if let Some(mut link) = state.connection.take() {
            link.unbind();
        }
        state.bound = false;
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl ConnectionInterface for Connection {
    fn is_bound(&self) -> bool {
        self.state().bound
    }

    fn bind(&self, dn: Option<&str>, password: Option<&str>) -> Result<(), Error> {
        let mut state = self.state();
        self.connect(&mut state)?;
        let Some(link) = state.connection.as_mut() else {
            return Err(Error::new(Class::Connection, "Can't contact LDAP server "));
        };
        if !link.bind(dn, password) {
            return Err(Self::bind_error(link));
        }
        state.bound = true;
        Ok(())
    }

    fn sasl_bind(&self, sasl: &SaslBind<'_>) -> Result<(), Error> {
        let mut state = self.state();
        self.connect(&mut state)?;
        let Some(link) = state.connection.as_mut() else {
            return Err(Error::new(Class::Connection, "Can't contact LDAP server "));
        };
        if !link.sasl_bind(sasl) {
            return Err(Self::bind_error(link));
        }
        state.bound = true;
        Ok(())
    }

    fn whoami(&self) -> Result<String, Error> {
        let mut state = self.state();
        let Some(link) = state.connection.as_mut() else {
            return Err(Error::new(
                Class::NotBound,
                format!(
                    "Cannot execute \"{CLASS}::whoami()\" before calling \"{CLASS}::saslBind()\"."
                ),
            ));
        };
        let Some(authz_id) = link.exop_whoami() else {
            return Err(Error::new(Class::Ldap, link.error()));
        };
        let mut parts = authz_id.splitn(2, ':');
        let kind = parts.next().unwrap_or_default();
        if kind != "dn" {
            // We can't handle "u:" prefixed authzIds as the PHP
            // extension can't either.
            return Err(Error::new(
                Class::Ldap,
                format!("Unsupported authzId \"{authz_id}\"."),
            ));
        }
        Ok(parts.next().unwrap_or_default().to_owned())
    }
}
