//! The tests of FilesystemTest.php that override `readlink()` or
//! `rename()` in a subclass or replace `usleep()`
//! (`Tests/Fixtures/usleep.php`).
//!
//! Upstream: symfony/filesystem Tests/FilesystemTest.php

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

use std::cell::{Cell, RefCell};
use std::fs::{File, create_dir, read, remove_dir_all, write};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{Filesystem, Native, dump_file, rename};
use crate::{Error, php};

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> io::Result<Self> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("symfony-filesystem-unit-{}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        create_dir(&path)?;
        Ok(Self(path))
    }

    fn bytes(&self, name: &str) -> Vec<u8> {
        self.0
            .join(name)
            .to_string_lossy()
            .into_owned()
            .into_bytes()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
#[test]
fn testDumpFileRejectsCircularSymlinks() -> TestResult {
    #[derive(Default)]
    struct CountedReadlink(Cell<u32>);

    impl Native for CountedReadlink {
        fn readlink(&self, path: &[u8]) -> Option<Vec<u8>> {
            self.0.update(|calls| calls + 1);
            assert!(self.0.get() <= 4, "Unbounded link resolution.");
            Filesystem.readlink(path)
        }
    }

    let ws = Workspace::new()?;
    std::os::unix::fs::symlink(ws.0.join("second"), ws.0.join("first"))?;
    std::os::unix::fs::symlink(ws.0.join("first"), ws.0.join("second"))?;

    let e = dump_file(&CountedReadlink::default(), &ws.bytes("first"), b"data")
        .expect_err("the links are circular");
    assert_eq!(
        format!(
            "Circular symbolic link detected at \"{}\".",
            ws.0.join("first").display()
        ),
        String::from_utf8_lossy(e.message())
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn testDumpFileReplacesALinkThatCannotBeRead() -> TestResult {
    struct FailedReadlink;

    impl Native for FailedReadlink {
        fn readlink(&self, _path: &[u8]) -> Option<Vec<u8>> {
            Some(Vec::new())
        }
    }

    let ws = Workspace::new()?;
    let link = ws.0.join("link");
    write(ws.0.join("file"), "keep")?;
    std::os::unix::fs::symlink(ws.0.join("file"), &link)?;

    dump_file(&FailedReadlink, &ws.bytes("link"), b"data")?;

    assert!(!link.is_symlink());
    assert_eq!(b"data".to_vec(), read(link)?);
    assert_eq!(b"keep".to_vec(), read(ws.0.join("file"))?);
    Ok(())
}

#[test]
fn testDumpFileReplacesAFileThatIsBeingRead() -> TestResult {
    struct ClosingUsleep(RefCell<Option<File>>);

    impl Native for ClosingUsleep {
        fn usleep(&self, _microseconds: u64) {
            self.0.take();
        }
    }

    let ws = Workspace::new()?;
    let filename = ws.0.join("foo.txt");
    write(&filename, "FOO BAR")?;
    let native = ClosingUsleep(RefCell::new(Some(File::open(&filename)?)));

    dump_file(&native, &ws.bytes("foo.txt"), b"bar")?;

    assert_eq!(b"bar".to_vec(), read(filename)?);
    Ok(())
}

#[test]
fn testRenameDoesNotWaitWhenTheTargetIsNotInUse() -> TestResult {
    #[derive(Default)]
    struct CountedUsleep(Cell<u32>);

    impl Native for CountedUsleep {
        fn usleep(&self, _microseconds: u64) {
            self.0.update(|calls| calls + 1);
        }
    }

    let ws = Workspace::new()?;
    create_dir(ws.0.join("dir"))?;
    write(ws.0.join("file"), "")?;
    write(ws.0.join("readonly"), "")?;
    php::chmod(&ws.bytes("readonly"), 0o444);

    let native = CountedUsleep::default();
    for (origin, target) in [("missing", "file"), ("file", "dir"), ("file", "readonly")] {
        // the last one succeeds where the target's mode does not matter
        let _ = rename(&native, &ws.bytes(origin), &ws.bytes(target), true);
    }

    php::chmod(&ws.bytes("readonly"), 0o666);
    assert_eq!(0, native.0.get());
    Ok(())
}

#[test]
fn testDumpFileKeepsATemporaryFileThatAnotherProcessCreatedWithTheSameName() -> TestResult {
    #[derive(Default)]
    struct OtherProcess(RefCell<Vec<u8>>);

    impl Native for OtherProcess {
        fn rename(&self, origin: &[u8], target: &[u8]) -> Result<(), Error> {
            rename(self, origin, target, true)?;
            php::file_put_contents(origin, b"other");
            self.0.replace(origin.to_vec());
            Ok(())
        }
    }

    let ws = Workspace::new()?;
    let native = OtherProcess::default();

    dump_file(&native, &ws.bytes("foo.txt"), b"bar")?;

    assert_eq!(
        Ok(b"other".to_vec()),
        php::file_get_contents(&native.0.borrow())
    );
    Ok(())
}
