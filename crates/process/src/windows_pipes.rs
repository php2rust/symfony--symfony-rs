//! Port of Symfony\Component\Process\Pipes\WindowsPipes.php: on Windows
//! the outputs of a child go to temporary files, not pipes.
//!
//! PHP cannot read a child's output pipes on Windows without hanging when
//! the output is large (PHP bug 51800), or without corrupting it (PHP bug
//! 65650), so upstream lets `cmd.exe` redirect standard output and error
//! output to two temporary files (`1>"…\sf_proc_00.out"
//! 2>"…\sf_proc_00.err"`), gives the child the null device for both, and
//! reads the files from where it stopped. A file is used while its
//! `.lock` file is locked, so processes that run at the same time take
//! the next free number. The port does the same, so a Windows child that
//! leaves a grandchild holding its outputs open does not keep `wait()`
//! from returning, as in PHP.
//!
//! This module holds the files; [`crate::pipes::Pipes`] writes the input
//! as on every system, and uses these files for the outputs on Windows.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Pipes/WindowsPipes.php

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::exception::{Error, Result};

/// One output file: the file the child writes, the handle it is read
/// with, and its locked `.lock` file.
struct OutputFile {
    /// Descriptor: 1 (`Process::STDOUT`) or 2 (`Process::STDERR`).
    fd: usize,
    path: PathBuf,
    handle: File,
    lock: File,
    /// `$readBytes[$type]`: how much of the file was read.
    read_bytes: u64,
}

/// `WindowsPipes`' files (`$files`, `$fileHandles`, `$lockHandles`,
/// `$readBytes`).
pub(crate) struct OutputFiles {
    files: Vec<OutputFile>,
}

/// The pipes and their names (`Process::OUT`, `Process::ERR`).
const PIPES: [(usize, &str); 2] = [(1, "out"), (2, "err")];

/// Opens a file with `fopen($file, 'w')`.
fn open_for_writing(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
}

/// `fopen($file, 'w')`, `fclose()` and `fopen($file, 'r')`: an empty
/// file, opened for reading.
fn open_empty_for_reading(path: &Path) -> std::io::Result<File> {
    drop(open_for_writing(path)?);
    File::open(path)
}

/// `$file.'.lock'`.
fn lock_path(path: &Path) -> PathBuf {
    let mut lock = path.as_os_str().to_owned();
    lock.push(".lock");
    PathBuf::from(lock)
}

impl OutputFiles {
    /// The constructor's loop: takes the first number whose two lock
    /// files this process can lock, in the system's temporary directory
    /// (`sys_get_temp_dir()`).
    pub fn new() -> Result<Self> {
        Self::in_dir(&std::env::temp_dir())
    }

    /// [`Self::new()`] in another directory.
    pub fn in_dir(dir: &Path) -> Result<Self> {
        'numbers: for i in 0_u32.. {
            let mut files: Vec<OutputFile> = Vec::with_capacity(PIPES.len());
            for (fd, name) in PIPES {
                let path = dir.join(format!("sf_proc_{i:02X}.{name}"));
                let lock_file = lock_path(&path);
                let lock = match open_for_writing(&lock_file) {
                    Ok(lock) => lock,
                    Err(_) if lock_file.exists() => continue 'numbers,
                    Err(error) => {
                        return Err(Error::runtime(format!(
                            "A temporary file could not be opened to write the process output: {error}"
                        )));
                    }
                };
                match lock.try_lock() {
                    Ok(()) => {}
                    Err(TryLockError::WouldBlock | TryLockError::Error(_)) => continue 'numbers,
                }
                // The lock of the files taken so far is released when
                // `files` is dropped, as upstream unlocks them.
                let Ok(handle) = open_empty_for_reading(&path) else {
                    continue 'numbers;
                };
                files.push(OutputFile {
                    fd,
                    path,
                    handle,
                    lock,
                    read_bytes: 0,
                });
            }
            return Ok(Self { files });
        }
        Err(Error::runtime(
            "A temporary file could not be opened to write the process output: unknown reason",
        ))
    }

    /// `getFiles()`: the descriptor and path of each file, for the
    /// command line's redirections.
    pub fn files(&self) -> impl Iterator<Item = (usize, &Path)> {
        self.files.iter().map(|file| (file.fd, file.path.as_path()))
    }

    /// Whether the files are still open (`$this->fileHandles` is not
    /// empty).
    pub fn is_open(&self) -> bool {
        !self.files.is_empty()
    }

    /// The read part of `readAndWrite()`: what each file got since the
    /// last read, by descriptor (1, then 2). With `close`, the files are
    /// closed and unlocked afterwards.
    pub fn read(&mut self, close: bool) -> Vec<(usize, Vec<u8>)> {
        let mut read = Vec::new();
        for file in &mut self.files {
            // stream_get_contents($fileHandle, -1, $this->readBytes[$type])
            let mut data = Vec::new();
            if file.handle.seek(SeekFrom::Start(file.read_bytes)).is_ok() {
                let _ = file.handle.read_to_end(&mut data);
            }
            if !data.is_empty() {
                file.read_bytes += data.len() as u64;
                read.push((file.fd, data));
            }
        }
        if close {
            self.close();
        }
        read
    }

    /// `close()`'s part for the files: `ftruncate()` (which fails, as the
    /// handle is only open for reading), `fclose()` and `flock(LOCK_UN)`.
    pub fn close(&mut self) {
        for file in self.files.drain(..) {
            let _ = file.handle.set_len(0);
            drop(file.handle);
            let _ = file.lock.unlock();
        }
    }
}

impl Drop for OutputFiles {
    /// `__destruct()`.
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// What a read returns when the files got nothing.
    const NOTHING: [(usize, Vec<u8>); 0] = [];

    /// A new directory for one test.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "symfony-process-windows-pipes-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(files: &OutputFiles) -> Vec<(usize, String)> {
        files
            .files()
            .map(|(fd, path)| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                (fd, name)
            })
            .collect()
    }

    #[test]
    fn takes_the_next_number_while_one_is_locked() {
        let dir = temp_dir("numbers");
        let first = OutputFiles::in_dir(&dir).unwrap();
        let second = OutputFiles::in_dir(&dir).unwrap();

        assert_eq!(
            names(&first),
            [
                (1, "sf_proc_00.out".to_owned()),
                (2, "sf_proc_00.err".to_owned())
            ]
        );
        assert_eq!(
            names(&second),
            [
                (1, "sf_proc_01.out".to_owned()),
                (2, "sf_proc_01.err".to_owned())
            ]
        );

        drop(first);
        let third = OutputFiles::in_dir(&dir).unwrap();
        assert_eq!(
            names(&third),
            [
                (1, "sf_proc_00.out".to_owned()),
                (2, "sf_proc_00.err".to_owned())
            ]
        );
    }

    #[test]
    fn reads_what_was_written_since_the_last_read() {
        let dir = temp_dir("read");
        let mut files = OutputFiles::in_dir(&dir).unwrap();
        let mut out = OpenOptions::new()
            .append(true)
            .open(dir.join("sf_proc_00.out"))
            .unwrap();
        let mut err = OpenOptions::new()
            .append(true)
            .open(dir.join("sf_proc_00.err"))
            .unwrap();

        assert_eq!(files.read(false), NOTHING);
        out.write_all(b"foo").unwrap();
        err.write_all(b"bar").unwrap();
        assert_eq!(
            files.read(false),
            [(1, b"foo".to_vec()), (2, b"bar".to_vec())]
        );
        out.write_all(b"baz").unwrap();
        assert_eq!(files.read(true), [(1, b"baz".to_vec())]);
        assert!(!files.is_open());
        assert_eq!(files.read(false), NOTHING);
    }

    #[test]
    fn truncates_the_files_of_a_number_it_takes_again() {
        let dir = temp_dir("truncate");
        std::fs::write(dir.join("sf_proc_00.out"), b"old output").unwrap();

        let mut files = OutputFiles::in_dir(&dir).unwrap();

        assert_eq!(files.read(false), NOTHING);
    }
}
