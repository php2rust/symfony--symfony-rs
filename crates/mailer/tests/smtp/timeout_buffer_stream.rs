//! Upstream: symfony/mailer Tests/Transport/Smtp/TimeoutBufferStream.php
//!
//! The test keeps a clone of the stream it gives the transport: both see
//! one state.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_rustfony_mailer::transport::smtp::stream::{AbstractStream, Stream};
use php2rs_rustfony_mailer::{Error, Result};

#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $closed, $timeoutArmed and $timeoutTriggered"
)]
struct State {
    buffer: VecDeque<Vec<u8>>,
    commands: Vec<Vec<u8>>,
    closed: bool,
    timeout_armed: bool,
    timeout_triggered: bool,
}

/// `class TimeoutBufferStream extends AbstractStream`.
#[derive(Debug)]
pub struct TimeoutBufferStream {
    base: AbstractStream,
    state: Arc<Mutex<State>>,
}

impl Clone for TimeoutBufferStream {
    fn clone(&self) -> Self {
        Self {
            base: AbstractStream::new(),
            state: self.state.clone(),
        }
    }
}

impl TimeoutBufferStream {
    /// `new TimeoutBufferStream()`.
    pub fn new() -> Self {
        Self {
            base: AbstractStream::new(),
            state: Arc::new(Mutex::new(State {
                closed: true,
                ..State::default()
            })),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getCommands()`.
    pub fn get_commands(&self) -> Vec<Vec<u8>> {
        self.state().commands.clone()
    }
}

impl Stream for TimeoutBufferStream {
    fn base(&mut self) -> &mut AbstractStream {
        &mut self.base
    }

    fn initialize(&mut self) -> Result<()> {
        let mut state = self.state();
        state.closed = false;
        state.buffer = VecDeque::from([b"220 localhost ESMTP\r\n".to_vec()]);
        Ok(())
    }

    fn read_connection_description(&self) -> String {
        "localhost".to_owned()
    }

    fn write(&mut self, bytes: &[u8], debug: bool) -> Result<()> {
        let mut state = self.state();
        if state.closed {
            return Err(Error::transport("Unable to write bytes on the wire."));
        }
        // Message body chunks are written with $debug === false and get no reply.
        if !debug {
            return Ok(());
        }
        state.commands.push(bytes.to_vec());
        if bytes == b"\r\n.\r\n" {
            // Server accepted the message; its reply is queued as usual, but the very
            // first time we simulate a timeout while reading it back.
            state
                .buffer
                .push_back(b"250 OK queued as 000501c4054c\r\n".to_vec());
            if !state.timeout_triggered {
                state.timeout_triggered = true;
                state.timeout_armed = true;
            }
            return Ok(());
        }
        let starts = |prefix: &[u8]| bytes.starts_with(prefix);
        let reply: &[u8] = if starts(b"HELO") || starts(b"EHLO") {
            b"250 localhost\r\n"
        } else if starts(b"RSET") {
            b"250 2.0.0 Resetting\r\n"
        } else if starts(b"DATA") {
            b"354 Enter message, ending with \".\" on a line by itself\r\n"
        } else if starts(b"QUIT") {
            b"221 Goodbye\r\n"
        } else {
            b"250 OK\r\n"
        };
        state.buffer.push_back(reply.to_vec());
        Ok(())
    }

    fn read_line(&mut self) -> Result<Vec<u8>> {
        let mut state = self.state();
        if state.timeout_armed {
            state.timeout_armed = false;
            return Err(Error::transport("Connection to \"localhost\" timed out."));
        }
        Ok(state.buffer.pop_front().unwrap_or_default())
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }

    fn terminate(&mut self) -> Result<()> {
        self.base.terminate();
        let mut state = self.state();
        state.closed = true;
        state.buffer.clear();
        Ok(())
    }
}
