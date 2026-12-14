//! Port of Symfony\Component\Mailer\Transport\Smtp\Stream\ProcessStream.php:
//! a command's standard input, output and error (`proc_open()`).
//!
//! The command runs as PHP's `proc_open()` runs a string: `/bin/sh -c`.
//! The output and the error are read by a thread each, so that
//! `hasPendingData()` and the non-blocking read of the error right after
//! the start need no `stream_select()` on a pipe.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Stream/ProcessStream.php

use std::any::Any;
use std::fmt;
use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use super::abstract_stream::{AbstractStream, Stream, StreamIo};
use crate::exception::{Error, Result};

/// The pipes of the running command.
struct ProcessIo {
    stdin: Option<ChildStdin>,
    stdout: Receiver<Vec<u8>>,
    pending: Vec<u8>,
    closed: bool,
}

impl ProcessIo {
    /// The rest of the output (`stream_get_contents($this->out)`).
    fn drain(&mut self) -> Vec<u8> {
        let mut out = std::mem::take(&mut self.pending);
        if !self.closed {
            while let Ok(chunk) = self.stdout.recv() {
                out.extend_from_slice(&chunk);
            }
            self.closed = true;
        }
        out
    }
}

impl StreamIo for ProcessIo {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        match self.stdin.as_mut() {
            Some(stdin) => stdin.write(bytes),
            None => Err(io::Error::from(io::ErrorKind::BrokenPipe)),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stdin.as_mut().map_or(Ok(()), Write::flush)
    }

    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.pending.is_empty() && !self.closed {
            match self.stdout.recv() {
                Ok(chunk) => self.pending = chunk,
                Err(_) => self.closed = true,
            }
        }
        let count = buffer.len().min(self.pending.len());
        buffer[..count].copy_from_slice(&self.pending[..count]);
        self.pending.drain(..count);
        Ok(count)
    }

    fn poll_readable(&mut self) -> bool {
        if !self.pending.is_empty() || self.closed {
            return true;
        }
        match self.stdout.try_recv() {
            Ok(chunk) => {
                self.pending = chunk;
                true
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.closed = true;
                true
            }
        }
    }

    fn into_any(self: Box<Self>) -> Box<dyn Any + Send> {
        self
    }
}

/// The running command (`$this->stream`, the process resource) and the
/// error read so far (`$this->err`).
struct Process {
    child: Child,
    stderr: Arc<Mutex<Vec<u8>>>,
    stderr_reader: JoinHandle<()>,
}

/// `final class ProcessStream extends AbstractStream`.
#[derive(Default)]
pub struct ProcessStream {
    base: AbstractStream,
    command: String,
    interactive: bool,
    process: Option<Process>,
}

impl fmt::Debug for ProcessStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProcessStream")
            .field("command", &self.command)
            .field("interactive", &self.interactive)
            .finish_non_exhaustive()
    }
}

impl ProcessStream {
    /// `new ProcessStream()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `setCommand()`.
    pub fn set_command(&mut self, command: &str) {
        command.clone_into(&mut self.command);
    }

    /// The command.
    pub fn get_command(&self) -> &str {
        &self.command
    }

    /// `setInteractive()`: a failed command is no error at `terminate()`.
    pub fn set_interactive(&mut self, interactive: bool) {
        self.interactive = interactive;
    }

    /// Whether the process resource (`$this->stream`) is set.
    pub fn is_running(&self) -> bool {
        self.process.is_some()
    }

    fn spawn(&self) -> io::Result<(Process, ProcessIo)> {
        let mut child = Command::new("/bin/sh")
            .arg("-c")
            .arg(&self.command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take();
        let mut stdout = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let mut stderr_pipe = child.stderr.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut chunk = [0; 8_192];
            while let Ok(count) = stdout.read(&mut chunk) {
                if count == 0 || sender.send(chunk[..count].to_vec()).is_err() {
                    break;
                }
            }
        });
        let stderr = Arc::new(Mutex::new(Vec::new()));
        let buffer = stderr.clone();
        let stderr_reader = thread::spawn(move || {
            let mut chunk = [0; 8_192];
            while let Ok(count) = stderr_pipe.read(&mut chunk) {
                if count == 0 {
                    break;
                }
                buffer
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend_from_slice(&chunk[..count]);
            }
        });
        Ok((
            Process {
                child,
                stderr,
                stderr_reader,
            },
            ProcessIo {
                stdin,
                stdout: receiver,
                pending: Vec::new(),
                closed: false,
            },
        ))
    }
}

impl Stream for ProcessStream {
    fn base(&mut self) -> &mut AbstractStream {
        &mut self.base
    }

    fn initialize(&mut self) -> Result<()> {
        let (process, io) = self
            .spawn()
            .map_err(|error| Error::transport(format!("Process could not be started: {error}")))?;
        // stream_get_contents() of the non-blocking error pipe
        let error = process
            .stderr
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        self.process = Some(process);
        self.base.set_io(Box::new(io));
        if !error.is_empty() && error != b"0" {
            return Err(Error::transport(format!(
                "Process could not be started: {}",
                String::from_utf8_lossy(&error)
            )));
        }
        Ok(())
    }

    fn terminate(&mut self) -> Result<()> {
        let mut message = None;
        if let Some(mut process) = self.process.take() {
            let out = match self
                .base
                .take_io()
                .map(|io| io.into_any().downcast::<ProcessIo>())
            {
                Some(Ok(mut io)) => {
                    // fclose($this->in)
                    io.stdin = None;
                    io.drain()
                }
                _ => Vec::new(),
            };
            let _ = process.stderr_reader.join();
            let err = process
                .stderr
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let code = process
                .child
                .wait()
                .ok()
                .and_then(|status| status.code())
                .unwrap_or(-1);
            if code != 0 {
                message = Some(format!(
                    "Process failed with exit code {code}: {}{}",
                    String::from_utf8_lossy(&out),
                    String::from_utf8_lossy(&err)
                ));
            }
        }
        self.base.terminate();
        match message {
            Some(message) if !self.interactive => Err(Error::transport(message)),
            _ => Ok(()),
        }
    }

    fn read_connection_description(&self) -> String {
        format!("process {}", self.command)
    }
}
