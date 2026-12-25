//! The tests of FilesystemTest.php at symfony/filesystem v8.1.15 that
//! replace `random_bytes()`, `realpath()` or `iterator_to_array()`
//! (`Tests/Fixtures/remove_collision.php`).
//!
//! Upstream: symfony/filesystem Tests/FilesystemTest.php

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

use std::cell::{Cell, RefCell};
use std::fs::{create_dir, read, read_dir, remove_dir, remove_dir_all, write};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{Native, do_remove};
use crate::Error;

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> io::Result<Self> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("symfony-filesystem-remove-{}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        create_dir(&path)?;
        Ok(Self(path))
    }

    /// A directory with one file whose content is its name.
    fn directory(&self, name: &str, file: &str) -> io::Result<PathBuf> {
        let path = self.0.join(name);
        create_dir(&path)?;
        write(path.join(file), file)?;
        Ok(path)
    }

    fn count(&self) -> io::Result<usize> {
        Ok(read_dir(&self.0)?.count())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = remove_dir_all(&self.0);
    }
}

fn bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().into_owned().into_bytes()
}

fn remove(native: &impl Native, path: &Path) -> Result<(), Error> {
    do_remove(native, vec![bytes(path)], false)
}

/// `str_repeat("\0", $length)`, counted.
#[derive(Default)]
struct Zeros {
    attempts: Cell<usize>,
}

impl Native for Zeros {
    fn random_bytes(&self) -> [u8; 2] {
        self.attempts.update(|n| n + 1);
        [0, 0]
    }
}

#[test]
fn testRemoveDoesNotDeleteExistingTemporaryDirectories() -> TestResult {
    let ws = Workspace::new()?;
    let directory = ws.directory("directory", "cache")?;
    let temporary = [".AAA", ".!!AAA", ".!!AAAAAAAAAAA"]
        .into_iter()
        .map(|name| ws.directory(name, "foreign"))
        .collect::<Result<Vec<_>, _>>()?;

    let native = Zeros::default();
    remove(&native, &directory)?;

    assert!(!directory.exists());
    assert_eq!(native.attempts.get(), 10);
    for path in temporary {
        assert_eq!(read(path.join("foreign"))?, b"foreign");
    }
    Ok(())
}

/// `str_repeat(\chr($attempts++), $length)`, and the directory first read.
#[derive(Default)]
struct Counting {
    attempts: Cell<u8>,
    removed: RefCell<Option<Vec<u8>>>,
}

impl Native for Counting {
    fn random_bytes(&self) -> [u8; 2] {
        [self.attempts.replace(self.attempts.get() + 1); 2]
    }

    fn entries(&self, dir: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        self.removed
            .borrow_mut()
            .get_or_insert_with(|| dir.to_vec());
        super::Php.entries(dir)
    }
}

#[test]
fn testRemoveRetriesTemporaryDirectoryCollisions() -> TestResult {
    let ws = Workspace::new()?;
    let directory = ws.directory("directory", "cache")?;
    let temporary = ws.directory(".AAA", "foreign")?;

    let native = Counting::default();
    remove(&native, &directory)?;

    assert_eq!(native.attempts.get(), 2);
    let removed = native.removed.take().ok_or("no directory was read")?;
    assert!(removed.ends_with(b"/.AQE/d"));
    assert!(!directory.exists());
    assert!(!ws.0.join(".AQE").exists());
    assert_eq!(read(temporary.join("foreign"))?, b"foreign");
    Ok(())
}

/// Removes `second` once the first directory is read. Upstream does it in
/// a fiber, which the second removal would leave only when it found the
/// first one's directory.
struct Concurrent {
    second: PathBuf,
    started: Cell<bool>,
}

impl Native for Concurrent {
    fn random_bytes(&self) -> [u8; 2] {
        [0, 0]
    }

    fn entries(&self, dir: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        let snapshot = super::Php.entries(dir);
        if !self.started.replace(true) {
            remove(self, &self.second).map_err(|e| e.to_string())?;
        }
        snapshot
    }
}

#[test]
fn testRemoveDoesNotInterfereWithConcurrentRemoval() -> TestResult {
    let ws = Workspace::new()?;
    let first = ws.directory("first", "first-cache")?;
    let second = ws.directory("second", "second-cache")?;

    let native = Concurrent {
        second,
        started: Cell::new(false),
    };
    remove(&native, &first)?;

    assert!(!first.exists());
    assert!(!native.second.exists());
    assert_eq!(ws.count()?, 0);
    Ok(())
}

/// Writes a file into the first directory read, after it was read.
#[derive(Default)]
struct Writing {
    written: Cell<bool>,
}

impl Native for Writing {
    fn entries(&self, dir: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        let snapshot = super::Php.entries(dir);
        if !self.written.replace(true) {
            let path = PathBuf::from(String::from_utf8_lossy(dir).into_owned());
            write(path.join("concurrent"), "concurrent").map_err(|e| e.to_string())?;
        }
        snapshot
    }
}

#[test]
fn testRemoveRestoresDirectoryWhenConcurrentWritePreventsRemoval() -> TestResult {
    let ws = Workspace::new()?;
    let directory = ws.directory("directory", "cache")?;

    let Err(e) = remove(&Writing::default(), &directory) else {
        panic!("Expected removal to fail.");
    };

    let expected = format!("Failed to remove directory \"{}\": ", directory.display());
    let message = String::from_utf8_lossy(e.message()).into_owned();
    assert!(message.contains(&expected), "{message}");
    assert_eq!(read(directory.join("concurrent"))?, b"concurrent");
    assert_eq!(ws.count()?, 1);
    Ok(())
}

/// Removes the directory when its real path is asked for.
#[derive(Default)]
struct Vanishing {
    attempts: Cell<usize>,
}

impl Native for Vanishing {
    fn random_bytes(&self) -> [u8; 2] {
        self.attempts.update(|n| n + 1);
        super::Php.random_bytes()
    }

    fn realpath(&self, path: &[u8]) -> Option<Vec<u8>> {
        let _ = remove_dir(String::from_utf8_lossy(path).into_owned());
        super::Php.realpath(path)
    }
}

#[test]
fn testRemoveIgnoresDirectoryRemovedConcurrently() -> TestResult {
    let ws = Workspace::new()?;
    let directory = ws.0.join("directory");
    create_dir(&directory)?;

    let native = Vanishing::default();
    remove(&native, &directory)?;

    assert_eq!(native.attempts.get(), 0);
    assert_eq!(ws.count()?, 0);
    Ok(())
}
