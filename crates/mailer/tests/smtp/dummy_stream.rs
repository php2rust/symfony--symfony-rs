//! Upstream: symfony/mailer Tests/Transport/Smtp/DummyStream.php
//!
//! The test keeps a clone of the stream it gives the transport: both see
//! one state, as the PHP test and the transport hold one object. The
//! anonymous subclasses of the SMTP tests are [`Variant`]s.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_rustfony_mailer::transport::smtp::stream::{AbstractStream, Stream};
use php2rs_rustfony_mailer::{Error, Result};

/// The anonymous subclasses of `DummyStream`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// `DummyStream` itself.
    Plain,
    /// After the first `NOOP`: a `250`, then a `421` (the replies are
    /// read before the parent's).
    FailNextPing,
    /// The greeting is a `421`.
    FailGreeting,
    /// [`Variant::FailNextPing`], with `hasPendingData()` true while
    /// replies are queued and `terminate()` dropping them.
    QueuedAfterPing,
    /// `PendingDataAfterStartTlsStream`: offers `STARTTLS`, and has
    /// pending data after that command.
    PendingDataAfterStartTls,
}

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the test stream's $closed and the anonymous subclasses' one-shot flag"
)]
struct State {
    next_response: Vec<u8>,
    commands: Vec<Vec<u8>>,
    closed: bool,
    responses: VecDeque<Vec<u8>>,
    armed: bool,
    pending_data: bool,
    tls_started: bool,
}

/// `class DummyStream extends AbstractStream`.
#[derive(Debug)]
pub struct DummyStream {
    base: AbstractStream,
    variant: Variant,
    state: Arc<Mutex<State>>,
}

impl Clone for DummyStream {
    fn clone(&self) -> Self {
        Self {
            base: AbstractStream::new(),
            variant: self.variant,
            state: self.state.clone(),
        }
    }
}

impl Default for DummyStream {
    fn default() -> Self {
        Self::new(Variant::Plain)
    }
}

impl DummyStream {
    /// `new DummyStream()` (or the anonymous subclass `variant`).
    pub fn new(variant: Variant) -> Self {
        Self {
            base: AbstractStream::new(),
            variant,
            state: Arc::new(Mutex::new(State {
                next_response: Vec::new(),
                commands: Vec::new(),
                closed: true,
                responses: VecDeque::new(),
                armed: true,
                pending_data: false,
                tls_started: false,
            })),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The stream as the transport takes it.
    pub fn boxed(&self) -> Box<dyn Stream> {
        Box::new(self.clone())
    }

    /// `getCommands()`.
    pub fn get_commands(&self) -> Vec<Vec<u8>> {
        self.state().commands.clone()
    }

    /// Whether `getCommands()` contains `command`.
    pub fn has_command(&self, command: &str) -> bool {
        self.state()
            .commands
            .iter()
            .any(|c| c.as_slice() == command.as_bytes())
    }

    /// The commands as text.
    pub fn commands_text(&self) -> Vec<String> {
        self.state()
            .commands
            .iter()
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect()
    }

    /// `clearCommands()`.
    pub fn clear_commands(&self) {
        self.state().commands.clear();
    }

    /// `close()`.
    pub fn close(&self) {
        self.state().closed = true;
    }

    /// `$stream->tlsStarted`.
    pub fn tls_started(&self) -> bool {
        self.state().tls_started
    }

    /// `isClosed()`.
    pub fn is_closed(&self) -> bool {
        self.state().closed
    }
}

/// The reply of `DummyStream` to `bytes`.
fn reply(bytes: &[u8]) -> &'static str {
    let starts = |prefix: &str| bytes.starts_with(prefix.as_bytes());
    if starts("EHLO") {
        "250 localhost\r\n250-AUTH PLAIN LOGIN CRAM-MD5 XOAUTH2"
    } else if starts("AUTH LOGIN") {
        "334 VXNlcm5hbWU6"
    } else if starts("dGVzdHVzZXI=") {
        "334 UGFzc3dvcmQ6"
    } else if starts("AUTH CRAM-MD5") {
        "334 PDAxMjM0NTY3ODkuMDEyMzQ1NjdAc3ltZm9ueT4="
    } else if starts("cDRzc3cwcmQ=")
        || starts("dGVzdHVzZXIgNTdlYzg2ODM5OWZhZThjY2M5OWFhZGVjZjhiZTAwNmY=")
        || starts("AUTH PLAIN")
        || starts("AUTH XOAUTH2")
    {
        "535 5.7.139 Authentication unsuccessful"
    } else if starts("RSET") {
        "250 2.0.0 Resetting"
    } else if starts("DATA") {
        "354 Enter message, ending with \".\" on a line by itself"
    } else if starts("QUIT") {
        "221 Goodbye"
    } else {
        "250 OK queued as 000501c4054c"
    }
}

impl Stream for DummyStream {
    fn base(&mut self) -> &mut AbstractStream {
        &mut self.base
    }

    fn initialize(&mut self) -> Result<()> {
        let mut state = self.state();
        state.closed = false;
        state.next_response = b"220 localhost ESMTP".to_vec();
        Ok(())
    }

    fn read_connection_description(&self) -> String {
        "null".to_owned()
    }

    fn write(&mut self, bytes: &[u8], _debug: bool) -> Result<()> {
        let variant = self.variant;
        let mut state = self.state();
        if state.closed {
            return Err(Error::transport("Unable to write bytes on the wire."));
        }
        state.commands.push(bytes.to_vec());
        if bytes.starts_with(b"dGltZWRvdXQ=") {
            return Err(Error::transport("Connection to \"localhost\" timed out."));
        }
        state.next_response = reply(bytes).as_bytes().to_vec();
        if matches!(variant, Variant::FailNextPing | Variant::QueuedAfterPing)
            && state.armed
            && bytes == b"NOOP\r\n"
        {
            state.armed = false;
            state.responses = VecDeque::from([
                b"250 2.0.0 OK\r\n".to_vec(),
                b"421 4.4.1 Connection timed out.\r\n".to_vec(),
            ]);
        }
        if variant == Variant::PendingDataAfterStartTls {
            let starttls = bytes.starts_with(b"STARTTLS");
            state.responses = if bytes.starts_with(b"EHLO") {
                VecDeque::from([b"250-localhost\r\n".to_vec(), b"250 STARTTLS\r\n".to_vec()])
            } else if starttls {
                VecDeque::from([b"220 2.0.0 Ready to start TLS\r\n".to_vec()])
            } else {
                VecDeque::new()
            };
            state.pending_data = starttls;
        }
        Ok(())
    }

    fn read_line(&mut self) -> Result<Vec<u8>> {
        let variant = self.variant;
        let mut state = self.state();
        if variant == Variant::FailGreeting && state.armed {
            state.armed = false;
            return Ok(b"421 4.3.2 Service not available\r\n".to_vec());
        }
        if let Some(response) = state.responses.pop_front() {
            return Ok(response);
        }
        let mut line = state.next_response.clone();
        line.extend_from_slice(b"\r\n");
        Ok(line)
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }

    fn has_pending_data(&mut self) -> bool {
        if self.variant == Variant::QueuedAfterPing {
            return !self.state().responses.is_empty();
        }
        if self.variant == Variant::PendingDataAfterStartTls {
            return self.state().pending_data;
        }
        self.base.has_pending_data()
    }

    fn start_tls(&mut self) -> Result<bool> {
        self.state().tls_started = true;
        Ok(true)
    }

    fn terminate(&mut self) -> Result<()> {
        self.base.terminate();
        let mut state = self.state();
        state.closed = true;
        if self.variant == Variant::QueuedAfterPing {
            state.responses.clear();
        }
        Ok(())
    }
}
