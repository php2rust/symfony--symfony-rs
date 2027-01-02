//! Port of Symfony\Component\Mailer\Transport\SendmailTransport.php: sends
//! through a `sendmail` command, as SMTP on its standard input (`-bs`) or
//! as the message alone (`-t`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/SendmailTransport.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
#[cfg(feature = "rate-limiter")]
use symfony_rate_limiter::RateLimiterFactoryInterface;

use crate::exception::{Class, Error, Result};
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::abstract_transport::AbstractTransport;
use crate::transport::smtp::SmtpTransport;
use crate::transport::smtp::stream::{ProcessStream, Stream, replace};
use crate::transport::transport_interface::{SharedTransport, TransportInterface};

/// `__CLASS__` in the log messages.
const CLASS: &str = "Symfony\\Component\\Mailer\\Transport\\SendmailTransport";

/// The default command.
const DEFAULT_COMMAND: &str = "/usr/sbin/sendmail -bs";

/// `escapeshellarg()`.
fn escapeshellarg(argument: &[u8]) -> Vec<u8> {
    let mut escaped = vec![b'\''];
    for &byte in argument {
        if byte == b'\'' {
            escaped.extend_from_slice(b"'\\''");
        } else {
            escaped.push(byte);
        }
    }
    escaped.push(b'\'');
    escaped
}

/// `class SendmailTransport extends AbstractTransport`.
pub struct SendmailTransport {
    base: AbstractTransport,
    command: String,
    /// `$this->stream` of the `-t` mode (the `-bs` mode's is the SMTP
    /// transport's).
    stream: Mutex<ProcessStream>,
    /// `$this->transport` of the `-bs` mode.
    transport: Option<SharedTransport>,
    smtp: Option<Arc<SmtpTransport>>,
}

impl fmt::Debug for SendmailTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendmailTransport")
            .field("base", &self.base)
            .field("command", &self.command)
            .field("stream", &*self.stream())
            .field("transport", &self.smtp)
            .finish()
    }
}

impl SendmailTransport {
    /// `SendmailTransport::class`.
    pub const CLASS: &'static str = CLASS;

    /// `new SendmailTransport($command, $dispatcher, $logger)`: the
    /// command needs `-bs` or `-t`; `/usr/sbin/sendmail -bs` by default.
    ///
    /// # Errors
    ///
    /// PHP's `InvalidArgumentException` for other flags.
    pub fn new(
        command: Option<&str>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        let base = AbstractTransport::new(dispatcher.clone(), logger.clone()).with_class(CLASS);
        let command = match command {
            Some(command) => {
                if !command.contains(" -bs") && !command.contains(" -t") {
                    return Err(Error::new(
                        Class::Other(
                            [
                                "InvalidArgumentException",
                                "LogicException",
                                "Exception",
                                "Throwable",
                            ]
                            .map(str::to_owned)
                            .to_vec(),
                        ),
                        format!(
                            "Unsupported sendmail command flags \"{command}\"; must be one of \"-bs\" or \"-t\" but can include additional flags."
                        ),
                    ));
                }
                command.to_owned()
            }
            None => DEFAULT_COMMAND.to_owned(),
        };
        let mut stream = ProcessStream::new();
        let smtp = if command.contains(" -bs") {
            let mut interactive = ProcessStream::new();
            interactive.set_command(&command);
            interactive.set_interactive(true);
            stream.set_command(&command);
            stream.set_interactive(true);
            Some(Arc::new(SmtpTransport::new(
                Some(Box::new(interactive)),
                dispatcher,
                logger,
            )))
        } else {
            None
        };
        Ok(Self {
            base,
            command,
            stream: Mutex::new(stream),
            transport: smtp.clone().map(|t| t as SharedTransport),
            smtp,
        })
    }

    fn stream(&self) -> MutexGuard<'_, ProcessStream> {
        self.stream.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The `AbstractTransport` part.
    pub fn base(&self) -> &AbstractTransport {
        &self.base
    }

    /// `$this->stream` of the `-t` mode, read by `f`.
    pub fn with_stream<R>(&self, f: impl FnOnce(&mut ProcessStream) -> R) -> R {
        f(&mut self.stream())
    }

    /// `$this->transport` of the `-bs` mode (its stream is the
    /// `ProcessStream` of the command).
    pub fn smtp_transport(&self) -> Option<&Arc<SmtpTransport>> {
        self.smtp.as_ref()
    }

    /// Sets `$this->transport` (upstream's test does it by reflection).
    pub fn set_transport(&mut self, transport: SharedTransport) {
        self.transport = Some(transport);
    }

    /// `stop()`: closes the connection of the `-bs` mode.
    ///
    /// # Errors
    ///
    /// What the stream's `terminate()` throws.
    pub fn stop(&self) -> Result<()> {
        match &self.transport {
            Some(transport) => transport.stop_connection(),
            None => Ok(()),
        }
    }

    fn do_send(&self, message: &mut SentMessage) -> Result<()> {
        let logger = self.base.get_logger();
        logger.debug(&format!("Email transport \"{CLASS}\" starting"), Vec::new());

        let mut command = self.command.clone().into_bytes();
        let (sender, recipients) = {
            let envelope = message.get_envelope().lock();
            (envelope.get_sender(), envelope.get_recipients())
        };
        let contains =
            |command: &[u8], needle: &[u8]| command.windows(needle.len()).any(|w| w == needle);
        if !recipients.is_empty() {
            command = String::from_utf8_lossy(&command)
                .replace(" -t", "")
                .into_bytes();
        }
        if !contains(&command, b" -f") {
            command.extend_from_slice(b" -f");
            command.extend_from_slice(&escapeshellarg(&sender?.get_encoded_address()?));
        }
        let mut chunks = replace(b"\r\n", b"\n", message.to_iterable()?);
        if !contains(&command, b" -i") && !contains(&command, b" -oi") {
            chunks = replace(b"\n.", b"\n..", chunks);
        }
        if !recipients.is_empty() {
            command.extend_from_slice(b" --");
        }
        for recipient in &recipients {
            command.push(b' ');
            command.extend_from_slice(&escapeshellarg(&recipient.get_encoded_address()?));
        }

        let mut stream = self.stream();
        stream.set_command(&String::from_utf8_lossy(&command));
        stream.initialize()?;
        for chunk in chunks {
            stream.write(&chunk, false)?;
        }
        stream.flush()?;
        stream.terminate()?;

        logger.debug(&format!("Email transport \"{CLASS}\" stopped"), Vec::new());
        Ok(())
    }
}

impl TransportInterface for SendmailTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        if let Some(transport) = &self.transport {
            return transport.send(message, envelope);
        }
        let name = self.to_string();
        self.base
            .send(&name, message, envelope, |sent| self.do_send(sent))
    }

    fn abstract_transport(&self) -> Option<&AbstractTransport> {
        Some(&self.base)
    }

    /// The transport of the `-bs` mode sends the messages, so the limiter
    /// is also for it.
    #[cfg(feature = "rate-limiter")]
    fn set_rate_limiter_factory(&self, rate_limiter_factory: Arc<dyn RateLimiterFactoryInterface>) {
        if let Some(transport) = &self.transport {
            transport.set_rate_limiter_factory(rate_limiter_factory.clone());
        }
        self.base.set_rate_limiter_factory(rate_limiter_factory);
    }

    fn stop_connection(&self) -> Result<()> {
        self.stop()
    }
}

impl fmt::Display for SendmailTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.transport {
            Some(transport) => transport.fmt(f),
            None => f.write_str("smtp://sendmail"),
        }
    }
}
