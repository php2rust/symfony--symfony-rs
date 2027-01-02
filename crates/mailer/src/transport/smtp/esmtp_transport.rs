//! Port of Symfony\Component\Mailer\Transport\Smtp\EsmtpTransport.php: SMTP
//! with EHLO, the server's capabilities, STARTTLS and authentication.
//!
//! `EsmtpTransport extends SmtpTransport` upstream: here it holds an
//! [`SmtpTransport`] whose state has the ESMTP part ([`Esmtp`]), and
//! derefs to it for the inherited methods. A subclass that overrides
//! `executeCommand()` (the tests' `CustomEsmtpTransport`) is a
//! [`CommandHook`] given to [`EsmtpTransport::with_command_hook`]; an
//! authenticator gets an [`EsmtpClient`] (`$client`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/EsmtpTransport.php

use std::fmt::{self, Write as _};
use std::ops::Deref;
use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::auth::{
    AuthenticatorInterface, CramMd5Authenticator, LoginAuthenticator, PlainAuthenticator,
    XOAuth2Authenticator,
};
use super::smtp_transport::{CommandHook, MessageIdParser, SmtpState, SmtpTransport, trim};
use super::stream::{SocketStream, Stream};
use crate::exception::{Error, Result};
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::abstract_transport::{AbstractTransport, TrackingHeaders};
use crate::transport::transport_interface::TransportInterface;

/// A shared authenticator.
pub type SharedAuthenticator = Arc<dyn AuthenticatorInterface>;

/// The properties `EsmtpTransport` adds.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's two independent properties $autoTls and $requireTls"
)]
pub struct Esmtp {
    authenticators: Vec<SharedAuthenticator>,
    username: String,
    password: String,
    /// `$this->capabilities`: names (upper case) and values, in order;
    /// `None` before EHLO (the uninitialized property).
    capabilities: Option<Vec<(String, Vec<String>)>>,
    auto_tls: bool,
    require_tls: bool,
}

impl fmt::Debug for Esmtp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let authenticators: Vec<&str> = self
            .authenticators
            .iter()
            .map(|a| a.get_auth_keyword())
            .collect();
        f.debug_struct("Esmtp")
            .field("authenticators", &authenticators)
            .field("username", &self.username)
            .field("password", &self.password)
            .field("capabilities", &self.capabilities)
            .field("auto_tls", &self.auto_tls)
            .field("require_tls", &self.require_tls)
            .finish()
    }
}

impl Esmtp {
    /// `array_key_exists($name, $this->capabilities)`.
    pub(crate) fn has_capability(&self, name: &str) -> bool {
        self.capability(name).is_some()
    }

    fn capability(&self, name: &str) -> Option<&Vec<String>> {
        self.capabilities
            .as_ref()?
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
    }
}

/// `parseCapabilities($ehloResponse)`.
fn parse_capabilities(response: &[u8]) -> Vec<(String, Vec<String>)> {
    let mut capabilities: Vec<(String, Vec<String>)> = Vec::new();
    let text = String::from_utf8_lossy(trim(response)).into_owned();
    for line in text.split("\r\n").skip(1) {
        // /^[0-9]{3}[ -]([A-Z0-9-]+)((?:[ =].*)?)$/Di
        let bytes = line.as_bytes();
        if bytes.len() < 5
            || !bytes[..3].iter().all(u8::is_ascii_digit)
            || !matches!(bytes[3], b' ' | b'-')
        {
            continue;
        }
        let rest = &line[4..];
        let name_len = rest
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'-')
            .count();
        if name_len == 0 {
            continue;
        }
        let (name, value) = rest.split_at(name_len);
        if !(value.is_empty() || value.starts_with([' ', '='])) || value.contains('\n') {
            continue;
        }
        let value = value.trim_start_matches([' ', '=']).to_ascii_uppercase();
        let values = if value.is_empty() || value == "0" {
            Vec::new()
        } else {
            value.split(' ').map(str::to_owned).collect()
        };
        let name = name.to_ascii_uppercase();
        match capabilities.iter_mut().find(|(n, _)| *n == name) {
            Some(entry) => entry.1 = values,
            None => capabilities.push((name, values)),
        }
    }
    capabilities
}

/// `$client` of an authenticator, and `$this` of an `executeCommand()`
/// override: the transport while it sends.
pub struct EsmtpClient<'a> {
    state: &'a mut SmtpState,
}

impl<'a> EsmtpClient<'a> {
    pub(crate) fn new(state: &'a mut SmtpState) -> Self {
        Self { state }
    }

    /// `$client->executeCommand($command, $codes)` (the override's, if
    /// any).
    ///
    /// # Errors
    ///
    /// The stream's errors and the `UnexpectedResponseException`.
    pub fn execute_command(&mut self, command: &[u8], codes: &[i64]) -> Result<Vec<u8>> {
        self.state.execute(command, codes)
    }

    /// `parent::executeCommand($command, $codes)` in an override:
    /// `EsmtpTransport::executeCommand()`.
    ///
    /// # Errors
    ///
    /// The stream's errors and the `UnexpectedResponseException`.
    pub fn parent_execute_command(&mut self, command: &[u8], codes: &[i64]) -> Result<Vec<u8>> {
        self.state.execute_esmtp(command, codes)
    }

    /// `getCapabilities()`: empty before EHLO.
    pub fn get_capabilities(&self) -> Vec<(String, Vec<String>)> {
        self.state
            .esmtp
            .as_ref()
            .and_then(|e| e.capabilities.clone())
            .unwrap_or_default()
    }

    /// `getUsername()`.
    pub fn get_username(&self) -> String {
        self.state
            .esmtp
            .as_ref()
            .map_or_else(String::new, |e| e.username.clone())
    }

    /// `getPassword()`.
    pub fn get_password(&self) -> String {
        self.state
            .esmtp
            .as_ref()
            .map_or_else(String::new, |e| e.password.clone())
    }

    /// `getLocalDomain()`.
    pub fn get_local_domain(&self) -> String {
        self.state.local_domain().to_owned()
    }
}

impl SmtpState {
    /// `EsmtpTransport::executeCommand()` (`SmtpTransport`'s for a plain
    /// SMTP transport).
    pub(crate) fn execute_esmtp(&mut self, command: &[u8], codes: &[i64]) -> Result<Vec<u8>> {
        if self.esmtp.is_some() && codes == [250] && command.starts_with(b"HELO ") {
            self.do_ehlo_command()
        } else {
            self.execute_smtp(command, codes)
        }
    }

    fn esmtp_mut(&mut self) -> &mut Esmtp {
        self.esmtp.get_or_insert_with(|| Esmtp {
            authenticators: Vec::new(),
            username: String::new(),
            password: String::new(),
            capabilities: None,
            auto_tls: true,
            require_tls: false,
        })
    }

    fn do_ehlo_command(&mut self) -> Result<Vec<u8>> {
        self.esmtp_mut().capabilities = Some(Vec::new());
        let ehlo = format!("EHLO {}\r\n", self.local_domain());
        let mut response = match self.execute(ehlo.as_bytes(), &[250]) {
            Ok(response) => response,
            Err(error) if error.is_transport_exception() => {
                if self.esmtp_mut().require_tls && !self.stream.is_tls() {
                    return Err(Error::transport(
                        "TLS required but neither TLS or STARTTLS are in use.",
                    )
                    .with_previous(Arc::new(error)));
                }
                let helo = format!("HELO {}\r\n", self.local_domain());
                return match self.execute_smtp(helo.as_bytes(), &[250]) {
                    Ok(response) => Ok(response),
                    Err(fallback) if fallback.is_transport_exception() => {
                        Err(if fallback.code() == 0 {
                            error
                        } else {
                            fallback
                        })
                    }
                    Err(fallback) => Err(fallback),
                };
            }
            Err(error) => return Err(error),
        };
        self.esmtp_mut().capabilities = Some(parse_capabilities(&response));

        let mut tls_started = self.stream.is_tls();
        let (auto_tls, starttls) = {
            let esmtp = self.esmtp_mut();
            (esmtp.auto_tls, esmtp.has_capability("STARTTLS"))
        };
        // WARNING: !$stream->isTLS() is right, 100% sure :)
        if auto_tls && !self.stream.is_tls() && starttls {
            self.execute(b"STARTTLS\r\n", &[220])?;
            if self.stream.has_pending_data() {
                return Err(Error::transport(
                    "Unable to connect with STARTTLS: the server sent unexpected data before the TLS handshake.",
                ));
            }
            if !self.stream.start_tls()? {
                return Err(Error::transport("Unable to connect with STARTTLS."));
            }
            tls_started = true;
            response = self.execute(ehlo.as_bytes(), &[250])?;
            self.esmtp_mut().capabilities = Some(parse_capabilities(&response));
        }
        if !tls_started && self.esmtp_mut().require_tls {
            return Err(Error::transport(
                "TLS required but neither TLS or STARTTLS are in use.",
            ));
        }
        if let Some(modes) = self.esmtp_mut().capability("AUTH").cloned() {
            self.handle_auth(&modes)?;
        }
        Ok(response)
    }

    fn handle_auth(&mut self, modes: &[String]) -> Result<()> {
        let (username, authenticators) = {
            let esmtp = self.esmtp_mut();
            (esmtp.username.clone(), esmtp.authenticators.clone())
        };
        if username.is_empty() {
            return Ok(());
        }
        let mut code = None;
        let mut auth_names = Vec::new();
        let mut errors: Vec<(String, String)> = Vec::new();
        let modes: Vec<String> = modes.iter().map(|m| m.to_ascii_lowercase()).collect();
        for authenticator in authenticators {
            let keyword = authenticator.get_auth_keyword().to_owned();
            if !modes.contains(&keyword.to_ascii_lowercase()) {
                continue;
            }
            auth_names.push(keyword.clone());
            match authenticator.authenticate(&mut EsmtpClient::new(self)) {
                Ok(()) => return Ok(()),
                Err(error)
                    if error.is_a(
                        "Symfony\\Component\\Mailer\\Exception\\UnexpectedResponseException",
                    ) =>
                {
                    code = Some(error.code());
                    match self.execute(b"RSET\r\n", &[250]) {
                        Err(reset) if !reset.is_transport_exception() => return Err(reset),
                        _ => {}
                    }
                    // keep the error message, but tries the other authenticators
                    match errors.iter_mut().find(|(name, _)| *name == keyword) {
                        Some(entry) => error.message().clone_into(&mut entry.1),
                        None => errors.push((keyword, error.message().to_owned())),
                    }
                }
                Err(error) => return Err(error),
            }
        }
        let code = code.filter(|c| *c != 0);
        if auth_names.is_empty() {
            return Err(Error::transport(format!(
                "Failed to find an authenticator supported by the SMTP server, which currently supports: \"{}\".",
                modes.join("\", \"")
            ))
            .with_code(code.unwrap_or(504)));
        }
        let mut message = format!(
            "Failed to authenticate on SMTP server with username \"{username}\" using the following authenticators: \"{}\".",
            auth_names.join("\", \"")
        );
        for (name, error) in errors {
            let _ = write!(message, " Authenticator \"{name}\" returned \"{error}\".");
        }
        Err(Error::transport(message).with_code(code.unwrap_or(535)))
    }
}

/// `class EsmtpTransport extends SmtpTransport`.
pub struct EsmtpTransport {
    smtp: SmtpTransport,
}

impl fmt::Debug for EsmtpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EsmtpTransport")
            .field("smtp", &self.smtp)
            .finish()
    }
}

impl Default for EsmtpTransport {
    fn default() -> Self {
        Self::new("localhost", 0, None, None, None, None, None)
    }
}

/// The default authenticators, roughly most secure and popular first.
fn default_authenticators() -> Vec<SharedAuthenticator> {
    vec![
        Arc::new(CramMd5Authenticator),
        Arc::new(PlainAuthenticator),
        Arc::new(LoginAuthenticator),
        Arc::new(XOAuth2Authenticator),
    ]
}

impl EsmtpTransport {
    /// `EsmtpTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Transport\\Smtp\\EsmtpTransport";

    /// `new EsmtpTransport($host, $port, $tls, $dispatcher, $logger,
    /// $stream, $authenticators)`: port 0 is 465 with TLS and 25
    /// without; TLS (`null`) is on for port 465, and for port 0 with
    /// another host than `localhost`.
    pub fn new(
        host: &str,
        port: i64,
        tls: Option<bool>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
        stream: Option<Box<dyn Stream>>,
        authenticators: Option<Vec<SharedAuthenticator>>,
    ) -> Self {
        let base = AbstractTransport::new(dispatcher, logger).with_class(Self::CLASS);
        let stream = stream.unwrap_or_else(|| Box::new(SocketStream::new()));
        let mut state = SmtpState::new(stream, base.get_logger().clone());
        state.esmtp_mut().authenticators = authenticators.unwrap_or_else(default_authenticators);
        // \defined('OPENSSL_VERSION_NUMBER'): TLS is always built in (rustls)
        let tls = tls.unwrap_or(port == 465 || (port == 0 && host != "localhost"));
        if !tls {
            state.stream.disable_tls();
        }
        let port = if port == 0 {
            if tls { 465 } else { 25 }
        } else {
            port
        };
        state.stream.set_host(host);
        state.stream.set_port(port);
        Self {
            smtp: SmtpTransport::with_state(base, state),
        }
    }

    /// A subclass of `EsmtpTransport`, of the class `class`.
    #[must_use]
    pub fn with_class(mut self, class: &'static str) -> Self {
        self.smtp.set_class(class);
        self
    }

    /// A subclass of `EsmtpTransport` that overrides `executeCommand()`.
    #[must_use]
    pub fn with_command_hook(self, hook: CommandHook) -> Self {
        self.smtp.set_hook(hook);
        self
    }

    /// A subclass of `EsmtpTransport` that overrides `addTrackingHeaders()`.
    #[must_use]
    pub const fn with_tracking_headers(mut self, tracking_headers: TrackingHeaders) -> Self {
        self.smtp.set_tracking_headers(tracking_headers);
        self
    }

    /// A subclass of `EsmtpTransport` that overrides `parseMessageId()`.
    #[must_use]
    pub fn with_message_id_parser(self, parser: MessageIdParser) -> Self {
        self.smtp.set_message_id_parser(parser);
        self
    }

    /// The `SmtpTransport` part.
    pub fn smtp(&self) -> &SmtpTransport {
        &self.smtp
    }

    /// `setUsername()`.
    pub fn set_username(&self, username: &str) {
        username.clone_into(&mut self.smtp.state().esmtp_mut().username);
    }

    /// `getUsername()`.
    pub fn get_username(&self) -> String {
        self.smtp.state().esmtp_mut().username.clone()
    }

    /// `setPassword()`.
    pub fn set_password(&self, password: &str) {
        password.clone_into(&mut self.smtp.state().esmtp_mut().password);
    }

    /// `getPassword()`.
    pub fn get_password(&self) -> String {
        self.smtp.state().esmtp_mut().password.clone()
    }

    /// `setAutoTls()`.
    pub fn set_auto_tls(&self, auto_tls: bool) {
        self.smtp.state().esmtp_mut().auto_tls = auto_tls;
    }

    /// `isAutoTls()`.
    pub fn is_auto_tls(&self) -> bool {
        self.smtp.state().esmtp_mut().auto_tls
    }

    /// `setRequireTls()`.
    pub fn set_require_tls(&self, require_tls: bool) {
        self.smtp.state().esmtp_mut().require_tls = require_tls;
    }

    /// `isTlsRequired()`.
    pub fn is_tls_required(&self) -> bool {
        self.smtp.state().esmtp_mut().require_tls
    }

    /// `setAuthenticators()`.
    pub fn set_authenticators(&self, authenticators: Vec<SharedAuthenticator>) {
        self.smtp.state().esmtp_mut().authenticators = authenticators;
    }

    /// `addAuthenticator()`.
    pub fn add_authenticator(&self, authenticator: SharedAuthenticator) {
        self.smtp
            .state()
            .esmtp_mut()
            .authenticators
            .push(authenticator);
    }
}

impl Deref for EsmtpTransport {
    type Target = SmtpTransport;

    /// The inherited methods.
    fn deref(&self) -> &SmtpTransport {
        &self.smtp
    }
}

impl TransportInterface for EsmtpTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.smtp.send(message, envelope)
    }

    fn abstract_transport(&self) -> Option<&AbstractTransport> {
        Some(self.smtp.base())
    }

    fn stop_connection(&self) -> Result<()> {
        self.smtp.stop()
    }
}

impl fmt::Display for EsmtpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.smtp.fmt(f)
    }
}

/// The parts of a bridge's `final class XSmtpTransport extends
/// EsmtpTransport` that do not depend on its constructor: the struct
/// (with field `esmtp`), `Deref` to [`EsmtpTransport`] (the inherited
/// methods), `Display`, [`TransportInterface`] and `PartialEq` (PHPUnit's
/// `assertEquals()`: the same DSN string, username and password). With
/// `, own_send` the subclass implements `TransportInterface` itself (an
/// overridden `send()`).
#[macro_export]
macro_rules! esmtp_subclass {
    ($(#[$meta:meta])* $name:ident) => {
        $crate::esmtp_subclass!($(#[$meta])* $name, own_send);

        impl $crate::transport::TransportInterface for $name {
            fn send(
                &self,
                message: &$crate::SharedMessage,
                envelope: ::std::option::Option<&$crate::EnvelopeRef>,
            ) -> $crate::exception::Result<::std::option::Option<$crate::SentMessage>> {
                $crate::transport::TransportInterface::send(&self.esmtp, message, envelope)
            }

            $crate::esmtp_subclass!(@inherited);
        }
    };
    // the methods of TransportInterface that every subclass inherits
    (@inherited) => {
        fn abstract_transport(
            &self,
        ) -> ::std::option::Option<&$crate::transport::AbstractTransport> {
            $crate::transport::TransportInterface::abstract_transport(&self.esmtp)
        }

        fn stop_connection(&self) -> $crate::exception::Result<()> {
            $crate::transport::TransportInterface::stop_connection(&self.esmtp)
        }
    };
    // a subclass that overrides send(): it implements TransportInterface
    ($(#[$meta:meta])* $name:ident, own_send) => {
        $(#[$meta])*
        #[derive(Debug)]
        pub struct $name {
            esmtp: $crate::transport::smtp::esmtp_transport::EsmtpTransport,
        }

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                self.to_string() == other.to_string()
                    && self.esmtp.get_username() == other.esmtp.get_username()
                    && self.esmtp.get_password() == other.esmtp.get_password()
            }
        }

        impl ::std::ops::Deref for $name {
            type Target = $crate::transport::smtp::esmtp_transport::EsmtpTransport;

            fn deref(&self) -> &Self::Target {
                &self.esmtp
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(&self.esmtp, f)
            }
        }
    };
}
