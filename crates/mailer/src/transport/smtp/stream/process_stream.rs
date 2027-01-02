//! Port of Symfony\Component\Mailer\Transport\Smtp\Stream\ProcessStream.php:
//! a command's standard input, output and error (`proc_open()`).
//!
//! The command runs as PHP's `proc_open()` runs a string: `/bin/sh -c`.
//! The output of an interactive command is read by a thread, so that
//! `hasPendingData()` needs no `stream_select()` on a pipe. The error, and
//! the output of another command, go to a temporary file, as upstream: a
//! full pipe cannot stop the command while the message is written. Without
//! a temporary file, threads read the pipes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/Smtp/Stream/ProcessStream.php

use std::any::Any;
use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek as _, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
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

/// `$this->err`.
enum ErrorOutput {
    /// The temporary file, also the output of a command that is not
    /// interactive.
    File(File),
    /// The pipe, read by a thread.
    Pipe(JoinHandle<Vec<u8>>),
}

impl ErrorOutput {
    /// What the command wrote, when it is done.
    fn contents(self) -> Vec<u8> {
        match self {
            Self::File(mut file) => {
                let mut contents = Vec::new();
                // an error that cannot be read is an empty one
                let _ = file.rewind().and_then(|()| file.read_to_end(&mut contents));
                contents
            }
            Self::Pipe(reader) => reader.join().unwrap_or_default(),
        }
    }
}

/// The running command (`$this->stream`, the process resource).
struct Process {
    child: Child,
    error: ErrorOutput,
}

/// `final class ProcessStream extends AbstractStream`.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $interactive and the switch of a test"
)]
pub struct ProcessStream {
    base: AbstractStream,
    command: String,
    interactive: bool,
    without_temporary_file: bool,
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

    /// As when `tmpfile()` gives `false`: the error is read from a pipe.
    #[doc(hidden)]
    pub fn set_without_temporary_file(&mut self) {
        self.without_temporary_file = true;
    }

    /// Whether the process resource (`$this->stream`) is set.
    pub fn is_running(&self) -> bool {
        self.process.is_some()
    }

    fn spawn(&self) -> io::Result<(Process, ProcessIo)> {
        let file = if self.without_temporary_file {
            None
        } else {
            tempfile::tempfile().ok()
        };
        // only an interactive command needs a pipe for its SMTP replies
        let stdout = match &file {
            Some(file) if !self.interactive => Stdio::from(file.try_clone()?),
            _ => Stdio::piped(),
        };
        let stderr = match &file {
            Some(file) => Stdio::from(file.try_clone()?),
            None => Stdio::piped(),
        };
        let mut child = Command::new("/bin/sh")
            .arg("-c")
            .arg(&self.command)
            .stdin(Stdio::piped())
            .stdout(stdout)
            .stderr(stderr)
            .spawn()?;
        let stdin = child.stdin.take();
        let (sender, receiver) = mpsc::channel();
        if let Some(mut stdout) = child.stdout.take() {
            thread::spawn(move || {
                let mut chunk = [0; 8_192];
                while let Ok(count) = stdout.read(&mut chunk) {
                    if count == 0 || sender.send(chunk[..count].to_vec()).is_err() {
                        break;
                    }
                }
            });
        }
        let error = match (file, child.stderr.take()) {
            (Some(file), _) => ErrorOutput::File(file),
            (None, stderr) => ErrorOutput::Pipe(thread::spawn(move || {
                let mut contents = Vec::new();
                if let Some(mut stderr) = stderr {
                    let _ = stderr.read_to_end(&mut contents);
                }
                contents
            })),
        };
        Ok((
            Process { child, error },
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
        self.process = Some(process);
        self.base.set_io(Box::new(io));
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
            let code = process
                .child
                .wait()
                .ok()
                .and_then(|status| status.code())
                .unwrap_or(-1);
            let err = process.error.contents();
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
