//! Port of Symfony\Component\Process\Pipes\PipesInterface.php,
//! AbstractPipes.php and UnixPipes.php: the descriptors of a child
//! process, writing its input and reading its outputs.
//!
//! PHP makes the pipes non-blocking and polls them with
//! `stream_select()`. Here a reader thread polls the output pipes
//! (`poll()`), reads the ready ones in descriptor order as PHP does
//! (standard output, then standard error, so output written before an
//! error output is read first) and sends what it reads to one channel;
//! a writer thread writes the input; the
//! process reads the channel when PHP would poll (`readAndWrite()`), with
//! the same 0.2 second wait (`Process::TIMEOUT_PRECISION`) when it
//! blocks. So output reaches callbacks at the same points as in PHP. The
//! input's values are taken one at a time, when the writer has written the
//! previous one, as PHP fills its input buffer only once it is empty.
//!
//! On Windows, as upstream's `WindowsPipes`, the outputs go to temporary
//! files ([`crate::windows_pipes`]) when they are read, and the input is
//! written as above. Pseudo-terminals are Unix only, as upstream's
//! `isPtySupported()` says.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Pipes/PipesInterface.php Pipes/AbstractPipes.php Pipes/UnixPipes.php Tests/Pipes/UnixPipesTest.php

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::fd::AsFd;
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::Duration;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::stream::{Resource, feof, fread};

use crate::exception::{Error, Result};
use crate::process_utils::{Input, InputIterator};
use crate::windows_pipes::OutputFiles;

/// `PipesInterface::CHUNK_SIZE`.
pub const CHUNK_SIZE: usize = 16384;

/// `UnixPipes::MAX_READ_SIZE`: reading stops once this many bytes of a pipe
/// were read, so that one piece of output stays bounded.
const MAX_READ_SIZE: usize = 1_048_576;

/// [`CHUNK_SIZE`] as `fread()`'s length.
const CHUNK_SIZE_I64: i64 = 16384;

/// `Process::TIMEOUT_PRECISION` (0.2 seconds): how long a blocking read
/// waits.
const TIMEOUT_PRECISION: Duration = Duration::from_millis(200);

/// An output pipe the reader thread polls.
#[cfg(unix)]
trait OutputPipe: Read + AsFd + Send {}

#[cfg(unix)]
impl<T: Read + AsFd + Send> OutputPipe for T {}

/// An output pipe of the child.
#[cfg(not(unix))]
trait OutputPipe: Read + Send {}

#[cfg(not(unix))]
impl<T: Read + Send> OutputPipe for T {}

/// The reader threads: one per output pipe (Windows has no `poll()` for
/// pipes), each reading until its pipe is at its end.
#[cfg(not(unix))]
fn read_outputs(readers: Vec<(usize, Box<dyn OutputPipe>)>, tx: &Sender<Event>) {
    let threads: Vec<_> = readers
        .into_iter()
        .map(|(fd, mut reader)| {
            let tx = tx.clone();
            thread::spawn(move || {
                let mut buffer = vec![0; CHUNK_SIZE];
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if tx.send(Event::Data(fd, buffer[..n].to_vec())).is_err() {
                                return;
                            }
                        }
                    }
                }
                let _ = tx.send(Event::Eof(fd));
            })
        })
        .collect();
    for thread in threads {
        let _ = thread.join();
    }
}

/// The reader thread: polls the output pipes and reads the ready ones in
/// descriptor order, until each is at its end.
#[cfg(unix)]
fn read_outputs(mut readers: Vec<(usize, Box<dyn OutputPipe>)>, tx: &Sender<Event>) {
    use rustix::event::{PollFd, PollFlags, poll};

    let mut buffer = vec![0; CHUNK_SIZE];
    while !readers.is_empty() {
        let ready: Vec<bool> = {
            let mut fds: Vec<PollFd<'_>> = readers
                .iter()
                .map(|(_, reader)| PollFd::new(reader, PollFlags::IN))
                .collect();
            match poll(&mut fds, None) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(_) => break,
            }
            fds.iter().map(|fd| !fd.revents().is_empty()).collect()
        };
        let mut closed = Vec::new();
        for (index, (fd, reader)) in readers.iter_mut().enumerate() {
            if !ready.get(index).copied().unwrap_or_default() {
                continue;
            }
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => closed.push(index),
                Ok(n) => {
                    if tx.send(Event::Data(*fd, buffer[..n].to_vec())).is_err() {
                        return;
                    }
                }
            }
        }
        for index in closed.into_iter().rev() {
            let (fd, _) = readers.remove(index);
            let _ = tx.send(Event::Eof(fd));
        }
    }
    for (fd, _) in readers {
        let _ = tx.send(Event::Eof(fd));
    }
}

/// What the reader and writer threads tell the process.
enum Event {
    /// Output read from descriptor 1 or 2.
    Data(usize, Vec<u8>),
    /// Descriptor 1 or 2 reached its end.
    Eof(usize),
    /// The writer wrote one value.
    Written,
}

/// What the writer thread writes.
enum WriteMessage {
    Bytes(Vec<u8>),
    /// A stream to copy until its end (PHP's `STDIN`).
    Reader(Box<dyn Read + Send>),
}

enum InputState {
    None,
    Text(Vec<u8>),
    Stream(Resource),
    Reader(Arc<Mutex<Option<Box<dyn Read + Send>>>>),
    Iterator {
        iterator: Arc<Mutex<InputIterator>>,
        debug_type: String,
        /// A stream the iterator yielded, read before its next value.
        current: Option<Resource>,
    },
}

/// The standard descriptors of a child process to start.
pub(crate) struct Descriptors {
    pub stdin: Stdio,
    pub stdout: Stdio,
    pub stderr: Stdio,
    /// The master side of the pseudo-terminal, in PTY mode.
    pub master: Option<File>,
}

/// The input pipe and what is written to it. It has its own locks, so that
/// an input callback can check the status of the process, which writes the
/// input too, and close the pipe if the child exited.
pub(crate) struct InputPipe {
    stdin: Mutex<Option<Sender<WriteMessage>>>,
    /// Values sent to the writer and not written yet.
    pending: Arc<AtomicUsize>,
    /// Locked while [`InputPipe::write()`] runs (`$writing`).
    input: Mutex<InputState>,
}

/// `UnixPipes`, or `WindowsPipes` when it has output files.
#[expect(clippy::struct_excessive_bools, reason = "UnixPipes' own flags")]
pub(crate) struct Pipes {
    /// `WindowsPipes`' output files.
    files: Option<OutputFiles>,
    input: Arc<InputPipe>,
    events: Option<Receiver<Event>>,
    /// Whether descriptors 1 and 2 are open.
    open: [bool; 3],
    have_read_support: bool,
    tty_mode: bool,
    pty_mode: bool,
    /// The child inherits the standard streams, except STDIN when an input
    /// is set.
    stdio_inherited: bool,
    has_input: bool,
}

/// `Process::isPtySupported()`: whether a pseudo-terminal opens.
pub(crate) fn is_pty_supported() -> bool {
    open_pty().is_ok()
}

/// A pseudo-terminal: its master, and the path of its slave.
#[cfg(unix)]
fn open_pty() -> std::io::Result<(File, std::path::PathBuf)> {
    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
    grantpt(&master)?;
    unlockpt(&master)?;
    let name = ptsname(&master, Vec::new())?;
    let path = php2rs_compatibility_tools::value::path::to_path(name.as_bytes())
        .ok_or_else(|| std::io::Error::other("invalid pseudo-terminal name"))?;
    Ok((File::from(master), path))
}

/// No pseudo-terminals on Windows (`isPtySupported()` is false there).
#[cfg(not(unix))]
fn open_pty() -> std::io::Result<(File, std::path::PathBuf)> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

impl InputPipe {
    fn stdin(&self) -> MutexGuard<'_, Option<Sender<WriteMessage>>> {
        self.stdin.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_open(&self) -> bool {
        self.stdin().is_some()
    }

    /// Whether the writer still has something to write.
    fn is_busy(&self) -> bool {
        self.pending.load(Ordering::SeqCst) > 0
    }

    /// The writer closes the pipe once it wrote what it was given.
    fn close(&self) {
        *self.stdin() = None;
    }

    fn send(&self, message: WriteMessage) {
        let mut stdin = self.stdin();
        if let Some(sender) = stdin.as_ref() {
            self.pending.fetch_add(1, Ordering::SeqCst);
            if sender.send(message).is_err() {
                self.pending.fetch_sub(1, Ordering::SeqCst);
                *stdin = None;
            }
        }
    }

    /// Reads what a stream has now; `true` once it reached its end.
    fn read_stream(&self, resource: &Resource) -> Result<bool> {
        loop {
            match fread(resource, CHUNK_SIZE_I64) {
                Ok(Some(data)) if !data.as_bytes().is_empty() => {
                    self.send(WriteMessage::Bytes(data.as_bytes().to_vec()));
                }
                // a stream that isn't readable at all, eg STDIN under nohup, doesn't reach its end: the process may not need its input
                Ok(None) if feof(resource).unwrap_or(true) => {
                    return Err(Error::runtime("Failed to read the process input stream."));
                }
                Ok(_) => break,
                Err(_) => return Ok(true),
            }
        }
        Ok(feof(resource).unwrap_or(true))
    }

    /// `AbstractPipes::write()`: gives the writer the next part of the
    /// input, and closes the input once it is used up. A call from an input
    /// callback of this method does nothing.
    pub fn write(&self) -> Result<()> {
        if !self.is_open() || self.is_busy() {
            return Ok(());
        }
        let mut input = match self.input.try_lock() {
            Ok(input) => input,
            Err(TryLockError::Poisoned(input)) => input.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(()),
        };
        let keep = match &mut *input {
            InputState::None => Ok(false),
            InputState::Text(text) => {
                if !text.is_empty() {
                    self.send(WriteMessage::Bytes(std::mem::take(text)));
                }
                Ok(false)
            }
            InputState::Stream(resource) => self.read_stream(resource).map(|ended| !ended),
            InputState::Reader(reader) => {
                let reader = reader.lock().unwrap_or_else(PoisonError::into_inner).take();
                if let Some(reader) = reader {
                    self.send(WriteMessage::Reader(reader));
                }
                Ok(false)
            }
            InputState::Iterator {
                iterator,
                debug_type,
                current,
            } => {
                if current.is_none() {
                    let next = iterator
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .next();
                    match next.transpose()? {
                        None => {
                            *input = InputState::None;
                            self.close();
                            return Ok(());
                        }
                        Some(Value::Resource(resource)) => *current = Some(resource),
                        Some(value) if value.is_scalar() => {
                            let bytes = value
                                .to_php_string()
                                .map_or_default(|s| s.as_bytes().to_vec());
                            if !bytes.is_empty() {
                                self.send(WriteMessage::Bytes(bytes));
                            }
                        }
                        Some(other) => {
                            return Err(Error::invalid_argument(format!(
                                "\"{debug_type}\" yielded a value of type \"{}\", but only scalars and stream resources are supported.",
                                other.debug_type()
                            )));
                        }
                    }
                }
                match current {
                    Some(resource) => self.read_stream(resource).map(|ended| {
                        if ended {
                            *current = None;
                        }
                        true
                    }),
                    None => Ok(true),
                }
            }
        };
        if !matches!(keep, Ok(true)) {
            // no input to read on resource, buffer is empty
            *input = InputState::None;
            self.close();
        }
        keep.map(drop)
    }
}

impl Pipes {
    /// `new UnixPipes($ttyMode, $ptyMode, $input, $haveReadSupport,
    /// $stdioInherited)`, or with `windows`, `new WindowsPipes($input,
    /// $haveReadSupport, $stdioInherited)`, which fails when it cannot open
    /// its temporary files.
    #[expect(clippy::fn_params_excessive_bools, reason = "the pipes' constructors")]
    pub fn new(
        windows: bool,
        tty_mode: bool,
        pty_mode: bool,
        input: Option<Input>,
        have_read_support: bool,
        stdio_inherited: bool,
    ) -> Result<Self> {
        let has_input = input.is_some();
        let files = if windows && have_read_support && !stdio_inherited {
            Some(OutputFiles::new()?)
        } else {
            None
        };
        let input = match input {
            None => InputState::None,
            Some(Input::Text(text)) => InputState::Text(text),
            Some(Input::Stream(resource)) => InputState::Stream(resource),
            Some(Input::Reader(reader)) => InputState::Reader(reader),
            Some(Input::Iterator {
                iterator,
                debug_type,
            }) => InputState::Iterator {
                iterator,
                debug_type,
                current: None,
            },
        };
        Ok(Self {
            files,
            input: Arc::new(InputPipe {
                stdin: Mutex::new(None),
                pending: Arc::new(AtomicUsize::new(0)),
                input: Mutex::new(input),
            }),
            events: None,
            open: [false; 3],
            have_read_support,
            tty_mode,
            pty_mode,
            stdio_inherited,
            has_input,
        })
    }

    /// `WindowsPipes::getFiles()`: the descriptor and path of each output
    /// file, which the command line redirects the outputs to.
    pub fn files(&self) -> impl Iterator<Item = (usize, &std::path::Path)> {
        self.files.iter().flat_map(OutputFiles::files)
    }

    /// `getDescriptors()`.
    pub fn descriptors(&self) -> std::io::Result<Descriptors> {
        // getInheritedStdioDescriptors()
        if self.stdio_inherited {
            return Ok(Descriptors {
                stdin: if self.has_input {
                    Stdio::piped()
                } else {
                    Stdio::inherit()
                },
                stdout: Stdio::inherit(),
                stderr: Stdio::inherit(),
                master: None,
            });
        }
        // WindowsPipes: the outputs are redirected within the command
        // line, and the process gets the null device
        if !self.have_read_support || self.files.is_some() {
            return Ok(Descriptors {
                stdin: Stdio::piped(),
                stdout: Stdio::null(),
                stderr: Stdio::null(),
                master: None,
            });
        }
        if self.tty_mode {
            return Ok(Descriptors {
                stdin: Stdio::from(File::open("/dev/tty")?),
                stdout: Stdio::from(OpenOptions::new().write(true).open("/dev/tty")?),
                stderr: Stdio::from(OpenOptions::new().write(true).open("/dev/tty")?),
                master: None,
            });
        }
        if self.pty_mode
            && let Ok((master, slave)) = open_pty()
        {
            let input = OpenOptions::new().read(true).write(true).open(&slave)?;
            let output = input.try_clone()?;
            return Ok(Descriptors {
                stdin: Stdio::from(input),
                stdout: Stdio::from(output),
                // stderr needs to be in a pipe to correctly split error and
                // output, since PHP will use the same stream for both
                stderr: Stdio::piped(),
                master: Some(master),
            });
        }
        Ok(Descriptors {
            stdin: Stdio::piped(),
            stdout: Stdio::piped(),
            stderr: Stdio::piped(),
            master: None,
        })
    }

    /// Takes the pipes of the started child (`proc_open()`'s `$pipes`) and
    /// starts the threads that read and write them.
    pub fn attach(&mut self, child: &mut std::process::Child, descriptors_master: Option<File>) {
        let (events_tx, events_rx) = mpsc::channel();
        let mut stdin: Option<Box<dyn Write + Send>> = None;
        let mut readers: Vec<(usize, Box<dyn OutputPipe>)> = Vec::new();
        if let Some(master) = descriptors_master {
            if let Ok(writer) = master.try_clone() {
                stdin = Some(Box::new(writer));
            }
            readers.push((1, Box::new(master)));
        }
        if let Some(pipe) = child.stdin.take() {
            stdin = Some(Box::new(pipe));
        }
        if let Some(pipe) = child.stdout.take() {
            readers.push((1, Box::new(pipe)));
        }
        if let Some(pipe) = child.stderr.take() {
            readers.push((2, Box::new(pipe)));
        }
        for (fd, _) in &readers {
            self.open[*fd] = true;
        }
        if !readers.is_empty() {
            let tx = events_tx.clone();
            thread::spawn(move || read_outputs(readers, &tx));
        }
        if let Some(mut writer) = stdin {
            let (tx, rx) = mpsc::channel::<WriteMessage>();
            let pending = Arc::clone(&self.input.pending);
            let events = events_tx;
            thread::spawn(move || {
                let mut broken = false;
                for message in rx {
                    match message {
                        WriteMessage::Bytes(bytes) => {
                            if !broken
                                && writer
                                    .write_all(&bytes)
                                    .and_then(|()| writer.flush())
                                    .is_err()
                            {
                                broken = true;
                            }
                        }
                        WriteMessage::Reader(mut reader) => {
                            if !broken && std::io::copy(&mut reader, &mut writer).is_err() {
                                broken = true;
                            }
                        }
                    }
                    pending.fetch_sub(1, Ordering::SeqCst);
                    let _ = events.send(Event::Written);
                }
            });
            *self.input.stdin() = Some(tx);
        }
        self.events = Some(events_rx);
    }

    /// The input pipe, to write to without a lock on the process.
    pub fn input(&self) -> Arc<InputPipe> {
        Arc::clone(&self.input)
    }

    /// `readAndWrite($blocking, $close)` after the input was written
    /// ([`InputPipe::write()`]): reads what the outputs have, waiting up to
    /// 0.2 seconds for something when `blocking`. The result is keyed by
    /// descriptor (1, then 2).
    pub fn read(&mut self, blocking: bool) -> Vec<(usize, Vec<u8>)> {
        if self.files.is_some() {
            return self.read_files(blocking);
        }
        let Some(events) = &self.events else {
            return Vec::new();
        };
        let reading = self.open[1] || self.open[2];
        let writing = self.input.is_busy();
        let first = if blocking && (reading || writing) {
            events.recv_timeout(TIMEOUT_PRECISION).ok()
        } else {
            events.try_recv().ok()
        };
        let mut read: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
        let mut next = first;
        while let Some(event) = next {
            self.apply(event, &mut read);
            next = match &self.events {
                Some(events) if !is_full(&read) => events.try_recv().ok(),
                _ => None,
            };
        }
        read.into_iter()
            .filter(|(_, data)| !data.is_empty())
            .collect()
    }

    /// `WindowsPipes::readAndWrite()` after `write()`: waits up to 0.2
    /// seconds when `blocking` (for the input to be written, if there is
    /// some to write), then reads what the output files got.
    fn read_files(&mut self, blocking: bool) -> Vec<(usize, Vec<u8>)> {
        let writing = self.input.is_busy();
        if blocking {
            if writing {
                if let Some(events) = &self.events {
                    let _ = events.recv_timeout(TIMEOUT_PRECISION);
                }
            } else if self.files.as_ref().is_some_and(OutputFiles::is_open) {
                thread::sleep(TIMEOUT_PRECISION);
            }
        }
        if let Some(events) = &self.events {
            while events.try_recv().is_ok() {}
        }
        self.files
            .as_mut()
            .map_or_else(Vec::new, |files| files.read(false))
    }

    fn apply(&mut self, event: Event, read: &mut BTreeMap<usize, Vec<u8>>) {
        match event {
            Event::Data(fd, data) => read.entry(fd).or_default().extend_from_slice(&data),
            Event::Eof(fd) => self.open[fd] = false,
            Event::Written => {}
        }
    }

    /// Reads what the outputs still hold once the process ended, after what
    /// was `read`: PHP reads the pipes until they are empty, one bounded
    /// piece at a time.
    pub fn read_remaining(&mut self, read: Vec<(usize, Vec<u8>)>) -> Vec<(usize, Vec<u8>)> {
        let mut read: BTreeMap<usize, Vec<u8>> = read.into_iter().collect();
        if let Some(files) = self.files.as_mut() {
            for (fd, data) in files.read(true) {
                read.entry(fd).or_default().extend_from_slice(&data);
            }
            return read.into_iter().collect();
        }
        while (self.open[1] || self.open[2]) && !is_full(&read) {
            let Some(events) = &self.events else {
                break;
            };
            match events.recv_timeout(Duration::from_millis(20)) {
                Ok(event) => self.apply(event, &mut read),
                Err(_) => break,
            }
        }
        read.into_iter()
            .filter(|(_, data)| !data.is_empty())
            .collect()
    }

    /// `haveReadSupport()`.
    pub const fn have_read_support(&self) -> bool {
        self.have_read_support
    }

    /// `areOpen()`.
    pub fn are_open(&self) -> bool {
        if let Some(files) = &self.files {
            return self.input.is_open() && files.is_open();
        }
        self.input.is_open() || self.open[1] || self.open[2]
    }

    /// `close()`.
    pub fn close(&mut self) {
        self.input.close();
        self.events = None;
        self.open = [false; 3];
        if let Some(files) = self.files.as_mut() {
            files.close();
        }
    }
}

/// Whether a pipe gave [`MAX_READ_SIZE`] bytes.
fn is_full(read: &BTreeMap<usize, Vec<u8>>) -> bool {
    read.values().any(|data| data.len() >= MAX_READ_SIZE)
}

/// Port of Symfony\Component\Process\Tests\Pipes\UnixPipesTest.php: the
/// reader thread's events stand for the stream that has more data.
#[cfg(test)]
#[allow(non_snake_case, reason = "PHPUnit's names")]
mod unix_pipes_test {
    use super::{CHUNK_SIZE, Event, MAX_READ_SIZE, Pipes, mpsc};

    #[test]
    fn testReadIsBoundedWhenMoreDataKeepsArriving() {
        let (events, receiver) = mpsc::channel();
        for _ in 0..3 * MAX_READ_SIZE / CHUNK_SIZE {
            events.send(Event::Data(1, vec![b'a'; CHUNK_SIZE])).unwrap();
        }
        events.send(Event::Eof(1)).unwrap();

        let mut pipes = Pipes::new(false, false, false, None, true, false).unwrap();
        pipes.open[1] = true;
        pipes.events = Some(receiver);

        let mut pieces = Vec::new();
        while pipes.are_open() {
            for (_, data) in pipes.read(false) {
                pieces.push(data.len());
            }
        }

        assert_eq!(3 * MAX_READ_SIZE, pieces.iter().sum::<usize>());
        assert_eq!(Some(&MAX_READ_SIZE), pieces.iter().max());
    }
}
