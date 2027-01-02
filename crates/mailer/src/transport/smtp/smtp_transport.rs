//! Port of Symfony\Component\Mailer\Transport\Smtp\SmtpTransport.php: sends
//! a message over SMTP (HELO, MAIL FROM, RCPT TO, DATA), keeps the
//! connection between messages (NOOP after `$pingThreshold` seconds,
//! a new connection after `$restartThreshold` messages) and closes it
//! when the server's reply may be out of step.
//!
//! The transport's state is one [`SmtpState`] behind a mutex, as a
//! transport is shared. `EsmtpTransport` (a subclass upstream) is the same
//! state with its ESMTP part set (see `esmtp_transport`); a PHP subclass
//! that overrides `executeCommand()` is a [`CommandHook`], one that
//! overrides `parseMessageId()` a [`MessageIdParser`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/SmtpTransport.php

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::regex::Pcre;
use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mime::Address;

use super::esmtp_transport::{Esmtp, EsmtpClient};
use super::stream::{ProcessStream, SocketStream, Stream};
use crate::exception::{Class, Error, Result};
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::abstract_transport::{AbstractTransport, TrackingHeaders, microtime};
use crate::transport::transport_interface::TransportInterface;

/// `__CLASS__` in the log messages.
const CLASS: &str = "Symfony\\Component\\Mailer\\Transport\\Smtp\\SmtpTransport";

/// A subclass's `executeCommand($command, $codes)`: it may change the
/// command and the response, and calls
/// [`EsmtpClient::parent_execute_command`] for `parent::executeCommand()`.
pub type CommandHook =
    Arc<dyn Fn(&mut EsmtpClient<'_>, &[u8], &[i64]) -> Result<Vec<u8>> + Send + Sync>;

/// A subclass's `parseMessageId($mtaResult)`: the message id in the
/// server's reply to the message's end, or `""` to keep the `Message-ID`.
pub type MessageIdParser = fn(&[u8]) -> String;

/// The properties of an `SmtpTransport` (and of an `EsmtpTransport`).
pub struct SmtpState {
    started: bool,
    restart_threshold: i64,
    restart_threshold_sleep: i64,
    restart_counter: i64,
    ping_threshold: i64,
    last_message_time: f64,
    pub(crate) stream: Box<dyn Stream>,
    domain: String,
    pub(crate) esmtp: Option<Esmtp>,
    hook: Option<CommandHook>,
    message_id_parser: MessageIdParser,
    logger: Arc<dyn LoggerInterface>,
}

impl fmt::Debug for SmtpState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stream: &dyn Any = &*self.stream;
        let mut s = f.debug_struct("SmtpState");
        s.field("started", &self.started)
            .field("restart_threshold", &self.restart_threshold)
            .field("restart_threshold_sleep", &self.restart_threshold_sleep)
            .field("ping_threshold", &self.ping_threshold)
            .field("domain", &self.domain)
            .field("esmtp", &self.esmtp);
        if let Some(socket) = stream.downcast_ref::<SocketStream>() {
            s.field("stream", socket);
        } else if let Some(process) = stream.downcast_ref::<ProcessStream>() {
            s.field("stream", process);
        } else {
            s.field("stream", &"...");
        }
        s.finish_non_exhaustive()
    }
}

/// `sscanf($response, '%3d')[0]`: an integer of at most 3 characters
/// (its sign included) after white space, `None` without a digit.
fn scan_code(response: &[u8]) -> Option<i64> {
    let start = response
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(response.len());
    let field = &response[start..response.len().min(start + 3)];
    let (negative, digits) = match field.first() {
        Some(b'-') => (true, &field[1..]),
        Some(b'+') => (false, &field[1..]),
        _ => (false, field),
    };
    let count = digits.iter().take_while(|b| b.is_ascii_digit()).count();
    if count == 0 {
        return None;
    }
    let value = digits[..count]
        .iter()
        .fold(0i64, |n, d| n * 10 + i64::from(d - b'0'));
    Some(if negative { -value } else { value })
}

/// `assertResponseCode($response, $codes)`.
///
/// # Errors
///
/// The `LogicException` without codes, the `UnexpectedResponseException`
/// for another code.
pub fn assert_response_code(response: &[u8], codes: &[i64]) -> Result<()> {
    if codes.is_empty() {
        return Err(Error::logic("You must set the expected response code."));
    }
    let code = scan_code(response);
    let valid = code.is_some_and(|code| codes.contains(&code));
    if !valid || response.is_empty() {
        let code = code.unwrap_or_default();
        let code_text = if code == 0 {
            "empty code".to_owned()
        } else {
            format!("code \"{code}\"")
        };
        let response_text = if response.is_empty() {
            String::new()
        } else {
            format!(
                ", with message \"{}\"",
                String::from_utf8_lossy(trim(response))
            )
        };
        let codes = codes
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("/");
        return Err(Error::new(
            Class::UnexpectedResponse,
            format!("Expected response code \"{codes}\" but got {code_text}{response_text}."),
        )
        .with_code(code));
    }
    Ok(())
}

/// `trim()`.
pub(crate) fn trim(bytes: &[u8]) -> &[u8] {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b);
    let start = bytes
        .iter()
        .position(|b| !is_space(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !is_space(b))
        .map_or(start, |p| p + 1);
    &bytes[start..end]
}

/// `parseMessageId($mtaResult)`. An id without a prefix must contain a
/// digit, so that a word like "queued" is not taken as the id.
pub fn parse_message_id(result: &[u8]) -> String {
    let Ok(pattern) = Pcre::new(
        br"/^250 (?:\S+ )?Ok:?+ (?:queued as |ids?=|(?=[A-Z._-]*+\d))(?P<id>[A-Z0-9._-]++)/im",
    ) else {
        return String::new();
    };
    match pattern.captures_from(result, 0) {
        Ok(Some(groups)) => groups
            .get(1)
            .copied()
            .flatten()
            .map_or_else(String::new, |(start, end)| {
                String::from_utf8_lossy(&result[start..end]).into_owned()
            }),
        _ => String::new(),
    }
}

/// `encodeData($chunks)`: the data with CRLF line ends and with a dot
/// added to each line that starts with a dot.
fn encode_data(chunks: impl IntoIterator<Item = Vec<u8>>) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut at_line_start = true;
    let mut after_cr = false;
    for chunk in chunks {
        let mut encoded = Vec::with_capacity(chunk.len());
        for byte in chunk {
            // a "\n" after a "\r" ends the line that the "\r" ended
            if std::mem::replace(&mut after_cr, byte == b'\r') && byte == b'\n' {
                continue;
            }
            if matches!(byte, b'\r' | b'\n') {
                encoded.extend_from_slice(b"\r\n");
                at_line_start = true;
                continue;
            }
            if at_line_start && byte == b'.' {
                encoded.push(b'.');
            }
            encoded.push(byte);
            at_line_start = false;
        }
        if !encoded.is_empty() {
            out.push(encoded);
        }
    }
    out
}

impl SmtpState {
    pub(crate) fn new(stream: Box<dyn Stream>, logger: Arc<dyn LoggerInterface>) -> Self {
        Self {
            started: false,
            restart_threshold: 100,
            restart_threshold_sleep: 0,
            restart_counter: 0,
            ping_threshold: 100,
            last_message_time: 0.0,
            stream,
            domain: "[127.0.0.1]".to_owned(),
            esmtp: None,
            hook: None,
            message_id_parser: parse_message_id,
            logger,
        }
    }

    fn debug(&self, message: &str) {
        self.logger.debug(message, Vec::new());
    }

    /// `getLocalDomain()`.
    pub(crate) fn local_domain(&self) -> &str {
        &self.domain
    }

    /// `$this->executeCommand()`: the subclass's override when there is
    /// one.
    pub(crate) fn execute(&mut self, command: &[u8], codes: &[i64]) -> Result<Vec<u8>> {
        match self.hook.clone() {
            Some(hook) => hook(&mut EsmtpClient::new(self), command, codes),
            None => self.execute_esmtp(command, codes),
        }
    }

    /// `SmtpTransport::executeCommand()`.
    pub(crate) fn execute_smtp(&mut self, command: &[u8], codes: &[i64]) -> Result<Vec<u8>> {
        self.stream.write(command, true)?;
        let response = self.get_full_response()?;
        assert_response_code(&response, codes)?;
        Ok(response)
    }

    fn get_full_response(&mut self) -> Result<Vec<u8>> {
        let mut response = Vec::new();
        loop {
            let line = self.stream.read_line()?;
            if line.is_empty() && !response.is_empty() {
                return Err(Error::transport("Incomplete multiline SMTP response."));
            }
            response.extend_from_slice(&line);
            let truthy = !line.is_empty() && line != b"0";
            if !(truthy && line.len() > 3 && !trim(&line[3..4]).is_empty()) {
                break;
            }
        }
        Ok(response)
    }

    fn do_send(&mut self, message: &mut SentMessage) -> Result<()> {
        // PHP compares an int threshold with a float time
        #[expect(clippy::cast_precision_loss, reason = "PHP's int to float comparison")]
        let threshold = self.ping_threshold as f64;
        if microtime() - self.last_message_time > threshold {
            self.ping()?;
        }
        let result = self.do_send_started(message);
        if let Err(mut error) = result {
            if error.is_transport_exception() {
                error.append_debug(&self.stream.get_debug());
                self.last_message_time = 0.0;
            }
            return Err(error);
        }
        Ok(())
    }

    fn do_send_started(&mut self, message: &mut SentMessage) -> Result<()> {
        if !self.started {
            self.start()?;
        }
        let (sender, recipients, smtputf8) = {
            let envelope = message.get_envelope().lock();
            (
                envelope.get_sender()?,
                envelope.get_recipients(),
                envelope.any_address_has_unicode_localpart()?,
            )
        };
        let recipients = recipients
            .iter()
            .map(Address::get_encoded_address)
            .collect::<std::result::Result<Vec<_>, _>>()?;
        self.do_mail_from_command(&sender.get_encoded_address()?, smtputf8)?;
        for recipient in recipients {
            self.do_rcpt_to_command(&recipient)?;
        }
        self.execute(b"DATA\r\n", &[354])?;
        let written = message.to_iterable().and_then(|chunks| {
            for chunk in encode_data(chunks) {
                self.stream.write(&chunk, false)?;
            }
            self.stream.flush()
        });
        if let Err(error) = written {
            self.stream.terminate()?;
            self.started = false;
            self.debug(&format!("Email transport \"{CLASS}\" stopped"));
            return Err(error);
        }
        let result = self.execute(b"\r\n.\r\n", &[250])?;
        message.append_debug(&self.stream.get_debug());
        self.last_message_time = microtime();
        if !result.is_empty() {
            let id = (self.message_id_parser)(&result);
            if !id.is_empty() {
                message.set_message_id(id);
            }
        }
        Ok(())
    }

    /// `serverSupportsSmtpUtf8()`.
    fn server_supports_smtp_utf8(&self) -> bool {
        self.esmtp
            .as_ref()
            .is_some_and(|esmtp| esmtp.has_capability("SMTPUTF8"))
    }

    fn do_helo_command(&mut self) -> Result<()> {
        let command = format!("HELO {}\r\n", self.domain);
        self.execute(command.as_bytes(), &[250])?;
        Ok(())
    }

    fn do_mail_from_command(&mut self, address: &[u8], smtputf8: bool) -> Result<()> {
        if smtputf8 && !self.server_supports_smtp_utf8() {
            return Err(Error::invalid_argument(
                "The SMTP server does not support the SMTPUTF8 extension required to send to addresses with non-ASCII characters in their local-part.",
            ));
        }
        let mut command = b"MAIL FROM:<".to_vec();
        command.extend_from_slice(address);
        command.push(b'>');
        if smtputf8 {
            command.extend_from_slice(b" SMTPUTF8");
        }
        command.extend_from_slice(b"\r\n");
        self.execute(&command, &[250])?;
        Ok(())
    }

    fn do_rcpt_to_command(&mut self, address: &[u8]) -> Result<()> {
        let mut command = b"RCPT TO:<".to_vec();
        command.extend_from_slice(address);
        command.extend_from_slice(b">\r\n");
        self.execute(&command, &[250, 251, 252])?;
        Ok(())
    }

    /// `start()`.
    pub(crate) fn start(&mut self) -> Result<()> {
        if self.started {
            return Ok(());
        }
        self.debug(&format!("Email transport \"{CLASS}\" starting"));
        self.stream.initialize()?;
        let greeted = self
            .get_full_response()
            .and_then(|response| assert_response_code(&response, &[220]))
            .and_then(|()| self.do_helo_command());
        if let Err(error) = greeted {
            if error.is_transport_exception() {
                self.stream.terminate()?;
            }
            return Err(error);
        }
        self.started = true;
        self.last_message_time = 0.0;
        self.debug(&format!("Email transport \"{CLASS}\" started"));
        Ok(())
    }

    /// `stop()`.
    pub(crate) fn stop(&mut self) -> Result<()> {
        if !self.started {
            return Ok(());
        }
        self.debug(&format!("Email transport \"{CLASS}\" stopping"));
        let quit = self.execute(b"QUIT\r\n", &[221]);
        let terminated = self.stream.terminate();
        self.started = false;
        self.debug(&format!("Email transport \"{CLASS}\" stopped"));
        match quit {
            Err(error) if !error.is_transport_exception() => Err(error),
            _ => terminated,
        }
    }

    fn ping(&mut self) -> Result<()> {
        if !self.started {
            return Ok(());
        }
        match self.execute(b"NOOP\r\n", &[250]) {
            Ok(_) => {
                if self.stream.has_pending_data() {
                    self.stop()?;
                }
                Ok(())
            }
            Err(error) if error.is_transport_exception() => self.stop(),
            Err(error) => Err(error),
        }
    }

    fn check_restart_threshold(&mut self) -> Result<()> {
        // when using sendmail via non-interactive mode, the transport is never "started"
        if !self.started {
            return Ok(());
        }
        self.restart_counter += 1;
        if self.restart_threshold <= 0 || self.restart_counter < self.restart_threshold {
            return Ok(());
        }
        self.stop()?;
        let sleep = self.restart_threshold_sleep;
        if sleep > 0 {
            self.debug(&format!(
                "Email transport \"{CLASS}\" sleeps for {sleep} seconds after stopping"
            ));
            std::thread::sleep(Duration::from_secs(sleep.unsigned_abs()));
        }
        self.restart_counter = 0;
        Ok(())
    }

    /// What `send()` does after a failure of `parent::send()`.
    fn recover(&mut self, error: &Error) -> Result<()> {
        if !self.started {
            return Ok(());
        }
        if error.is_a("Symfony\\Component\\Mailer\\Exception\\UnexpectedResponseException")
            && error.code() != 421
        {
            // The server replied with an unexpected code: the connection is
            // still in sync, so it can be reused after resetting the session.
            match self.execute(b"RSET\r\n", &[250]) {
                // the next message must start a new transaction on a clean
                // connection
                Err(reset) if reset.is_transport_exception() => self.stop(),
                result => result.map(|_| ()),
            }
        } else {
            // A 421 means the server is closing the channel, and any other
            // failure (timeout, broken pipe, ...) may have left an unread
            // reply in the socket buffer: close the connection.
            self.stop()
        }
    }
}

/// `class SmtpTransport extends AbstractTransport`.
pub struct SmtpTransport {
    base: AbstractTransport,
    state: Mutex<SmtpState>,
}

impl fmt::Debug for SmtpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpTransport")
            .field("base", &self.base)
            .field("state", &*self.state())
            .finish()
    }
}

impl SmtpTransport {
    /// `SmtpTransport::class`.
    pub const CLASS: &'static str = CLASS;

    /// `new SmtpTransport($stream, $dispatcher, $logger)`: a
    /// `SocketStream` by default.
    pub fn new(
        stream: Option<Box<dyn Stream>>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        let base = AbstractTransport::new(dispatcher, logger).with_class(CLASS);
        let stream = stream.unwrap_or_else(|| Box::new(SocketStream::new()));
        let state = SmtpState::new(stream, base.get_logger().clone());
        Self {
            base,
            state: Mutex::new(state),
        }
    }

    pub(crate) fn with_state(base: AbstractTransport, state: SmtpState) -> Self {
        Self {
            base,
            state: Mutex::new(state),
        }
    }

    /// The class that extends this one.
    pub(crate) const fn set_class(&mut self, class: &'static str) {
        self.base.set_class(class);
    }

    pub(crate) const fn set_tracking_headers(&mut self, tracking_headers: TrackingHeaders) {
        self.base.set_tracking_headers(tracking_headers);
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, SmtpState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The `AbstractTransport` part (`setMaxPerSecond()`).
    pub fn base(&self) -> &AbstractTransport {
        &self.base
    }

    /// `getStream()`, read or changed by `f`.
    pub fn with_stream<R>(&self, f: impl FnOnce(&mut dyn Stream) -> R) -> R {
        f(&mut *self.state().stream)
    }

    /// `$stream`, replaced (tests set it through `ReflectionProperty`).
    pub fn set_stream(&self, stream: Box<dyn Stream>) {
        self.state().stream = stream;
    }

    /// `setRestartThreshold($threshold, $sleep)`: the connection is closed
    /// after `$threshold` messages (0 is no limit), and the next message
    /// opens a new one.
    pub fn set_restart_threshold(&self, threshold: i64, sleep: i64) {
        let mut state = self.state();
        state.restart_threshold = threshold;
        state.restart_threshold_sleep = sleep;
    }

    /// `setPingThreshold($seconds)`.
    pub fn set_ping_threshold(&self, seconds: i64) {
        self.state().ping_threshold = seconds;
    }

    /// `setLocalDomain($domain)`: an IP address in square brackets.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` of a domain with control characters.
    pub fn set_local_domain(&self, domain: &str) -> Result<()> {
        if domain.bytes().any(|b| b < 0x20 || b == 0x7f) {
            return Err(Error::invalid_argument(
                "The local domain name must not contain control characters.",
            ));
        }
        let domain = if !domain.is_empty() && !domain.starts_with('[') {
            if php2rs_compatibility_tools::value::net::validate_ip(domain.as_bytes(), true, false) {
                format!("[{domain}]")
            } else if php2rs_compatibility_tools::value::net::validate_ip(
                domain.as_bytes(),
                false,
                true,
            ) {
                format!("[IPv6:{domain}]")
            } else {
                domain.to_owned()
            }
        } else {
            domain.to_owned()
        };
        self.state().domain = domain;
        Ok(())
    }

    /// `getLocalDomain()`.
    pub fn get_local_domain(&self) -> String {
        self.state().domain.clone()
    }

    /// `executeCommand($command, $codes)`: the response.
    ///
    /// # Errors
    ///
    /// The stream's errors and the `UnexpectedResponseException`.
    pub fn execute_command(&self, command: &[u8], codes: &[i64]) -> Result<Vec<u8>> {
        self.state().execute(command, codes)
    }

    /// `start()`.
    ///
    /// # Errors
    ///
    /// The connection's errors, and the greeting's or HELO's unexpected
    /// response.
    pub fn start(&self) -> Result<()> {
        self.state().start()
    }

    /// `stop()`.
    ///
    /// # Errors
    ///
    /// What the stream's `terminate()` throws.
    pub fn stop(&self) -> Result<()> {
        self.state().stop()
    }

    pub(crate) fn set_message_id_parser(&self, parser: MessageIdParser) {
        self.state().message_id_parser = parser;
    }

    pub(crate) fn set_hook(&self, hook: CommandHook) {
        self.state().hook = Some(hook);
    }
}

impl TransportInterface for SmtpTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        let name = self.to_string();
        let result = self
            .base
            .send(&name, message, envelope, |sent| self.state().do_send(sent));
        match result {
            Err(error) => {
                if error.is_transport_exception() {
                    self.state().recover(&error)?;
                }
                Err(error)
            }
            Ok(sent) => {
                self.state().check_restart_threshold()?;
                Ok(sent)
            }
        }
    }

    fn abstract_transport(&self) -> Option<&AbstractTransport> {
        Some(&self.base)
    }

    fn stop_connection(&self) -> Result<()> {
        self.stop()
    }
}

impl fmt::Display for SmtpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state();
        let stream: &dyn Any = &*state.stream;
        let Some(socket) = stream.downcast_ref::<SocketStream>() else {
            return f.write_str("smtp://sendmail");
        };
        let tls = socket.is_tls();
        write!(
            f,
            "smtp{}://{}",
            if tls { "s" } else { "" },
            socket.get_host()
        )?;
        let port = socket.get_port();
        if !(port == 25 || (tls && port == 465)) {
            write!(f, ":{port}")?;
        }
        Ok(())
    }
}

impl Drop for SmtpTransport {
    /// `__destruct()`: `stop()`.
    fn drop(&mut self) {
        let state = self.state.get_mut().unwrap_or_else(PoisonError::into_inner);
        // a destructor's exception is lost here
        let _ = state.stop();
    }
}
