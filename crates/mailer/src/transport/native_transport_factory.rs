//! Port of Symfony\Component\Mailer\Transport\NativeTransportFactory.php:
//! `native://` DSNs, configured from php.ini (`sendmail_path`; `SMTP` and
//! `smtp_port` on Windows).
//!
//! There is no php.ini: the factory reads the settings through an
//! [`IniGet`] function, PHP's defaults unless another is given (as
//! upstream's test replaces `ini_get()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/NativeTransportFactory.php

use std::fmt;
use std::sync::Arc;

use crate::exception::{Error, Result};
use crate::transport::abstract_transport_factory::AbstractTransportFactory;
use crate::transport::dsn::Dsn;
use crate::transport::sendmail_transport::SendmailTransport;
use crate::transport::smtp::SmtpTransport;
use crate::transport::smtp::stream::{SocketStream, Stream};
use crate::transport::transport_factory_interface::TransportFactoryInterface;
use crate::transport::transport_interface::SharedTransport;

const SCHEMES: &[&str] = &["native"];

/// `ini_get($key)`: the setting, `''` when not set.
pub type IniGet = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// PHP's `ini_get()` with no php.ini: the built-in defaults of PHP 8.4
/// on Linux (`sendmail_path` is `/usr/sbin/sendmail -t -i`).
pub fn default_ini_get(key: &str) -> String {
    match key {
        "sendmail_path" if !cfg!(windows) => "/usr/sbin/sendmail -t -i".to_owned(),
        "SMTP" => "localhost".to_owned(),
        "smtp_port" => "25".to_owned(),
        _ => String::new(),
    }
}

/// `final class NativeTransportFactory extends AbstractTransportFactory`.
#[derive(Clone)]
pub struct NativeTransportFactory {
    base: AbstractTransportFactory,
    ini_get: IniGet,
}

impl fmt::Debug for NativeTransportFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NativeTransportFactory")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl Default for NativeTransportFactory {
    fn default() -> Self {
        Self::new(AbstractTransportFactory::default())
    }
}

impl NativeTransportFactory {
    /// `NativeTransportFactory::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Transport\\NativeTransportFactory";

    /// `new NativeTransportFactory($dispatcher, $client, $logger)`.
    pub fn new(base: AbstractTransportFactory) -> Self {
        Self::with_ini_get(base, Arc::new(default_ini_get))
    }

    /// A factory that reads the settings with `ini_get`.
    pub fn with_ini_get(base: AbstractTransportFactory, ini_get: IniGet) -> Self {
        Self { base, ini_get }
    }
}

impl TransportFactoryInterface for NativeTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        if !SCHEMES.contains(&dsn.get_scheme()) {
            return Err(Error::unsupported_scheme(dsn, Some("native"), SCHEMES));
        }
        let sendmail_path = (self.ini_get)("sendmail_path");
        if !sendmail_path.is_empty() && sendmail_path != "0" {
            return Ok(Arc::new(SendmailTransport::new(
                Some(&sendmail_path),
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            )?));
        }
        if !cfg!(windows) {
            return Err(Error::transport(
                "sendmail_path is not configured in php.ini.",
            ));
        }
        // Only for windows hosts; at this point non-windows
        // host have already thrown an exception or returned a transport
        let host = (self.ini_get)("SMTP");
        let port = php2rs_compatibility_tools::value::ops::to_int(
            &php2rs_compatibility_tools::value::Value::string((self.ini_get)("smtp_port")),
        );
        if host.is_empty() || host == "0" || port == 0 {
            return Err(Error::transport(
                "smtp or smtp_port is not configured in php.ini.",
            ));
        }
        let mut stream = SocketStream::new().with_host(&host).with_port(port);
        if port != 465 {
            stream.disable_tls();
        }
        Ok(Arc::new(SmtpTransport::new(
            Some(Box::new(stream)),
            self.base.dispatcher.clone(),
            self.base.logger.clone(),
        )))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, SCHEMES)
    }
}
