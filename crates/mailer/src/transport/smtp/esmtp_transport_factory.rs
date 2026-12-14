//! Port of Symfony\Component\Mailer\Transport\Smtp\EsmtpTransportFactory.php:
//! `smtp://` and `smtps://` DSNs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/EsmtpTransportFactory.php

use std::any::Any;
use std::sync::Arc;

use php_value::array::Key;
use php_value::filter::{FILTER_VALIDATE_BOOLEAN, filter_var};
use php_value::{PhpArray, Value, ops};

use super::esmtp_transport::EsmtpTransport;
use super::stream::SocketStream;
use crate::exception::{Error, Result};
use crate::transport::abstract_transport_factory::AbstractTransportFactory;
use crate::transport::dsn::Dsn;
use crate::transport::transport_factory_interface::TransportFactoryInterface;
use crate::transport::transport_interface::SharedTransport;

const SCHEMES: &[&str] = &["smtp", "smtps"];

/// `final class EsmtpTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct EsmtpTransportFactory {
    base: AbstractTransportFactory,
}

/// `filter_var($value, FILTER_VALIDATE_BOOL)`.
fn is_true(value: &Value) -> bool {
    filter_var(value, FILTER_VALIDATE_BOOLEAN, &Value::Null).is_ok_and(|v| v.is_truthy())
}

/// `'' === $value`.
fn is_empty_string(value: &Value) -> bool {
    matches!(value, Value::String(s) if s.is_empty())
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

impl EsmtpTransportFactory {
    /// `EsmtpTransportFactory::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Transport\\Smtp\\EsmtpTransportFactory";

    /// `new EsmtpTransportFactory($dispatcher, $client, $logger)`.
    pub fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }

    /// `create($dsn)`, as the `EsmtpTransport` it is.
    ///
    /// # Errors
    ///
    /// The `UnsupportedSchemeException` of another scheme, and the
    /// `InvalidArgumentException` of a local domain with control
    /// characters.
    pub fn create_esmtp(&self, dsn: &Dsn) -> Result<EsmtpTransport> {
        if !SCHEMES.contains(&dsn.get_scheme()) {
            return Err(Error::unsupported_scheme(dsn, Some("smtp"), SCHEMES));
        }
        let auto_tls = is_empty_string(&dsn.get_option("auto_tls", Value::Null))
            || is_true(&dsn.get_option("auto_tls", Value::Bool(true)));
        let tls = if dsn.get_scheme() == "smtps" {
            Some(true)
        } else if auto_tls {
            None
        } else {
            Some(false)
        };
        let port = dsn.get_port(Some(0)).unwrap_or_default();
        let transport = EsmtpTransport::new(
            dsn.get_host(),
            port,
            tls,
            self.base.dispatcher.clone(),
            self.base.logger.clone(),
            None,
            None,
        );
        transport.set_auto_tls(auto_tls);
        transport.set_require_tls(dsn.get_boolean_option("require_tls", false));

        transport.with_stream(|stream| {
            let stream: &mut dyn Any = stream;
            let Some(stream) = stream.downcast_mut::<SocketStream>() else {
                return;
            };
            let source_ip = string(&dsn.get_option("source_ip", Value::string("")));
            if !source_ip.is_empty() {
                stream.set_source_ip(&source_ip);
            }
            let mut options = stream.get_stream_options().clone();
            let mut ssl = match options.get(&Key::from("ssl")) {
                Some(Value::Array(ssl)) => ssl.clone(),
                _ => PhpArray::new(),
            };
            let no_verify = !is_empty_string(&dsn.get_option("verify_peer", Value::Null))
                && !is_true(&dsn.get_option("verify_peer", Value::Bool(true)));
            if no_verify {
                ssl.insert("verify_peer", Value::Bool(false));
                ssl.insert("verify_peer_name", Value::Bool(false));
            }
            let fingerprint = dsn.get_option("peer_fingerprint", Value::Null);
            let has_fingerprint = !fingerprint.is_null();
            if has_fingerprint {
                ssl.insert("peer_fingerprint", fingerprint);
            }
            let changed = no_verify || has_fingerprint;
            if changed {
                options.insert("ssl", Value::Array(ssl));
            }
            stream.set_stream_options(options);
        });

        if let Some(user) = dsn.get_user().filter(|u| !u.is_empty() && *u != "0") {
            transport.set_username(user);
        }
        if let Some(password) = dsn.get_password().filter(|p| !p.is_empty() && *p != "0") {
            transport.set_password(password);
        }
        let local_domain = dsn.get_option("local_domain", Value::Null);
        if !local_domain.is_null() {
            transport.set_local_domain(&string(&local_domain))?;
        }
        let max_per_second = dsn.get_option("max_per_second", Value::Null);
        if !max_per_second.is_null() {
            transport
                .base()
                .set_max_per_second(ops::to_float(&max_per_second));
        }
        let restart_threshold = dsn.get_option("restart_threshold", Value::Null);
        if !restart_threshold.is_null() {
            transport.set_restart_threshold(
                ops::to_int(&restart_threshold),
                ops::to_int(&dsn.get_option("restart_threshold_sleep", Value::Int(0))),
            );
        }
        let ping_threshold = dsn.get_option("ping_threshold", Value::Null);
        if !ping_threshold.is_null() {
            transport.set_ping_threshold(ops::to_int(&ping_threshold));
        }
        Ok(transport)
    }
}

impl TransportFactoryInterface for EsmtpTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_esmtp(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, SCHEMES)
    }
}
