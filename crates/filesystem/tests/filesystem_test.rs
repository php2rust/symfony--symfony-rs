//! FilesystemTest.php at symfony/filesystem v8.1.9: all its tests but
//! those of stream resources and of stream wrappers other than `file://`
//! and `http://` (`n/a` in parity/symfony/filesystem.tsv). Upstream's
//! `chown()`/`chgrp()` tests run on Unix only (`posix` missing elsewhere),
//! as here. Tests that `chdir()` take a lock around the change, as the
//! working directory is the process's. `mirror()`'s custom iterator is
//! the port's `RecursiveDirectoryIterator` walk.
//! Names and assertions are PHPUnit's. The workspace is a private
//! temporary directory (`FilesystemTestCase::setUp()`). Rust cannot set the
//! process umask safely, so testDumpFile expects `0666 & ~umask()` for
//! the umask the tests run with, where upstream sets it to 0o002 first
//! (testAppendToFile* too).
//! Mode tests are skipped on Windows, as upstream's are.
//!
//! Upstream: symfony/filesystem Tests/FilesystemTest.php Tests/FilesystemTestCase.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use symfony_filesystem::Owner;
use symfony_filesystem::{
    Class, Error, Filesystem, MirrorOptions, RecursiveDirectoryIterator, php,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Workspace {
    path: PathBuf,
    real: Vec<u8>,
}

impl Workspace {
    fn new() -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or_default(|d| d.as_nanos());
        let path = std::env::temp_dir().join(format!(
            "symfony-filesystem-test-{}-{n}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create the workspace");
        let real =
            symfony_finder::fs::realpath(path.to_string_lossy().as_bytes()).expect("realpath");
        Self { path, real }
    }

    fn join(&self, suffix: &str) -> Vec<u8> {
        let mut p = self.real.clone();
        p.extend_from_slice(suffix.as_bytes());
        p
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn os(path: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(path).into_owned())
}

fn contents(path: &[u8]) -> Vec<u8> {
    std::fs::read(os(path)).expect("read a file")
}

#[cfg(unix)]
fn perms(path: &[u8]) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(os(path))
        .expect("stat")
        .permissions()
        .mode()
        & 0o777
}

#[track_caller]
fn expect_io<T: std::fmt::Debug>(result: Result<T, Error>, pattern: &str) {
    match result {
        Ok(v) => panic!("expected an IOException, got Ok({v:?})"),
        Err(e) => {
            assert_eq!(e.class(), Class::Io, "{e}");
            let message = String::from_utf8_lossy(e.message()).into_owned();
            let re = regex_lite(pattern);
            assert!(re(&message), "{message:?} does not match {pattern:?}");
        }
    }
}

/// A `^...$` pattern with `.+` wildcards only, enough for upstream's
/// `expectExceptionMessageMatches()` here.
fn regex_lite(pattern: &str) -> impl Fn(&str) -> bool {
    let parts: Vec<String> = pattern.split(".+").map(str::to_owned).collect();
    move |text: &str| {
        let mut rest = text;
        for (i, part) in parts.iter().enumerate() {
            if i == 0 {
                let Some(r) = rest.strip_prefix(part.as_str()) else {
                    return false;
                };
                rest = r;
            } else if i == parts.len() - 1 {
                return rest.len() > part.len() && rest.ends_with(part.as_str());
            } else {
                let Some(at) = rest.get(1..).and_then(|r| r.find(part.as_str())) else {
                    return false;
                };
                rest = &rest[1 + at + part.len()..];
            }
        }
        parts.len() == 1 && rest.is_empty()
    }
}

#[test]
fn testDumpFile() -> TestResult {
    let ws = Workspace::new();
    let filename = ws.join("/foo/baz.txt");
    Filesystem::new().dump_file(&filename, b"bar")?;
    assert!(os(&filename).exists());
    assert_eq!(contents(&filename), b"bar");
    #[cfg(unix)]
    assert_eq!(perms(&filename), 0o666 & !php::umask());
    Ok(())
}

#[test]
fn testDumpFileOverwritesAnExistingFile() -> TestResult {
    let ws = Workspace::new();
    let filename = ws.join("/foo.txt");
    std::fs::write(os(&filename), "FOO BAR")?;
    Filesystem::new().dump_file(&filename, b"bar")?;
    assert!(os(&filename).exists());
    assert_eq!(contents(&filename), b"bar");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testDumpFileFollowsSymlink() -> TestResult {
    let ws = Workspace::new();
    let filesystem = Filesystem::new();
    let filename = ws.join("/foo.txt");
    std::fs::write(os(&filename), "FOO BAR")?;
    let link_a = ws.join("/bar.txt");
    let link_b = ws.join("/baz.txt");
    std::os::unix::fs::symlink(os(&filename), os(&link_a))?;
    std::os::unix::fs::symlink(os(&link_a), os(&link_b))?;

    filesystem.dump_file(&link_b, b"bar")?;

    for path in [&filename, &link_a, &link_b] {
        assert!(os(path).exists());
        assert_eq!(contents(path), b"bar");
    }

    std::fs::remove_file(os(&filename))?;
    filesystem.dump_file(&link_b, b"baz")?;

    assert!(os(&filename).exists());
    for path in [&filename, &link_a, &link_b] {
        assert_eq!(contents(path), b"baz");
    }
    Ok(())
}

#[test]
fn testDumpFileWithFileScheme() -> TestResult {
    let ws = Workspace::new();
    let mut filename = b"file://".to_vec();
    filename.extend_from_slice(&ws.join("/foo/baz.txt"));
    Filesystem::new().dump_file(&filename, b"bar")?;
    assert!(symfony_finder::fs::file_exists(&filename));
    assert_eq!(contents(&ws.join("/foo/baz.txt")), b"bar");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testDumpFileCleansUpAfterFailure() -> TestResult {
    let ws = Workspace::new();
    let filesystem = Filesystem::new();
    let target = ws.join("/dump-file");
    std::fs::write(os(&target), "")?;
    filesystem.chmod(&[&target], 0o444, 0)?;
    let _ = filesystem.dump_file(&target, b"any content");
    filesystem.chmod(&[&target], 0o666, 0)?;

    let entries: Vec<_> = std::fs::read_dir(&ws.path)?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<Result<_, _>>()?;
    assert_eq!(entries, vec![std::ffi::OsString::from("dump-file")]);
    Ok(())
}

#[test]
fn testReadFile() -> TestResult {
    let file = format!("{}/Cargo.toml", env!("CARGO_MANIFEST_DIR"));
    let read = Filesystem::new().read_file(file.as_bytes())?;
    assert_eq!(read, std::fs::read(&file)?);
    Ok(())
}

#[test]
fn testReadNonExistentFile() {
    let file = format!("{}/tests/invalid", env!("CARGO_MANIFEST_DIR"));
    expect_io(
        Filesystem::new().read_file(file.as_bytes()),
        "Failed to read file \".+tests/invalid\": file_get_contents(.+tests/invalid): Failed to open stream: No such file or directory",
    );
}

#[test]
fn testReadDirectory() {
    let dir = format!("{}/tests", env!("CARGO_MANIFEST_DIR"));
    expect_io(
        Filesystem::new().read_file(dir.as_bytes()),
        "Failed to read file \".+tests\": File is a directory.",
    );
}

#[cfg(unix)]
#[test]
fn testChmodChangesFileMode() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    std::fs::write(os(&file), "")?;
    let filesystem = Filesystem::new();
    filesystem.chmod(&[&file], 0o400, 0)?;
    filesystem.chmod(&[&dir], 0o753, 0)?;
    assert_eq!(perms(&dir), 0o753);
    assert_eq!(perms(&file), 0o400);
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChmodAppliesUmask() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    std::fs::write(os(&file), "")?;
    Filesystem::new().chmod(&[&file], 0o770, 0o022)?;
    assert_eq!(perms(&file), 0o750);
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChmodChangesModeOfArrayOfFiles() -> TestResult {
    let ws = Workspace::new();
    let directory = ws.join("/directory");
    let file = ws.join("/file");
    std::fs::create_dir(os(&directory))?;
    std::fs::write(os(&file), "")?;
    Filesystem::new().chmod(&[&directory, &file], 0o753, 0)?;
    assert_eq!(perms(&file), 0o753);
    assert_eq!(perms(&directory), 0o753);
    Ok(())
}

#[test]
fn testTempnam() -> TestResult {
    let ws = Workspace::new();
    let filename = Filesystem::new().tempnam(&ws.real, b"foo")?;
    assert!(os(&filename).exists());
    Ok(())
}

#[test]
fn testTempnamTrimsTrailingWhitespaceFromTruncatedPrefix() -> TestResult {
    let ws = Workspace::new();
    let prefix = format!("{} suffix", "a".repeat(62));
    let filename = Filesystem::new().tempnam(&ws.real, prefix.as_bytes())?;
    assert!(os(&filename).exists());
    let base = symfony_filesystem::filesystem::basename(&filename);
    assert!(!base.contains(&b' '));
    Ok(())
}

#[test]
fn testTempnamWithFileScheme() -> TestResult {
    let ws = Workspace::new();
    let mut dirname = b"file://".to_vec();
    dirname.extend_from_slice(&ws.real);
    let filename = Filesystem::new().tempnam(&dirname, b"foo")?;
    assert!(filename.starts_with(b"file://"));
    assert!(symfony_finder::fs::file_exists(&filename));
    Ok(())
}

#[test]
fn testTempnamOnUnwritableFallsBackToSysTmp() -> TestResult {
    let ws = Workspace::new();
    let mut dirname = b"file://".to_vec();
    dirname.extend_from_slice(&ws.join("/does_not_exist"));
    let filename = Filesystem::new().tempnam(&dirname, b"bar")?;
    let real_temp = symfony_finder::fs::realpath(&php::sys_get_temp_dir()).unwrap_or_default();
    let mut prefix = b"file://".to_vec();
    prefix.extend_from_slice(&real_temp);
    while prefix.last() == Some(&b'/') {
        prefix.pop();
    }
    assert!(filename.starts_with(&prefix));
    assert!(symfony_finder::fs::file_exists(&filename));
    php::unlink(&filename);
    Ok(())
}

/// `touch($file, time() - 1000)`.
fn touch_back(path: &[u8], seconds: u64) -> std::io::Result<i64> {
    let time = std::time::SystemTime::now() - std::time::Duration::from_secs(seconds);
    let whole = time
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(whole);
    std::fs::File::options()
        .write(true)
        .open(os(path))?
        .set_modified(time)?;
    Ok(i64::try_from(whole).unwrap_or_default())
}

fn touch_at(path: &[u8], whole: i64) -> std::io::Result<()> {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(whole.unsigned_abs());
    std::fs::File::options()
        .write(true)
        .open(os(path))?
        .set_modified(time)
}

/// Whether a mode that denies access binds this process: it does not
/// for root, where upstream skips the test.
#[cfg(unix)]
fn modes_bind(ws: &Workspace) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let probe = os(&ws.join("/mode_probe"));
    std::fs::write(&probe, "x").expect("write the probe");
    std::fs::set_permissions(&probe, std::fs::Permissions::from_mode(0o222)).expect("chmod");
    let binds = std::fs::File::open(&probe).is_err();
    let _ = std::fs::remove_file(&probe);
    binds
}

#[test]
fn testCopyCreatesNewFile() -> TestResult {
    let ws = Workspace::new();
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    Filesystem::new().copy(&source, &target, false)?;
    assert!(os(&target).exists());
    assert_eq!(contents(&target), b"SOURCE FILE");
    Ok(())
}

#[test]
fn testCopyFails() {
    let ws = Workspace::new();
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    let e = Filesystem::new().copy(&source, &target, false).unwrap_err();
    assert!(e.is_io(), "{e}");
}

#[cfg(unix)]
#[test]
fn testCopyUnreadableFileFails() -> TestResult {
    let ws = Workspace::new();
    if !modes_bind(&ws) {
        return Ok(()); // markTestSkipped: superuser
    }
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    Filesystem::new().chmod(&[&source], 0o222, 0)?;
    let e = Filesystem::new().copy(&source, &target, false).unwrap_err();
    assert!(e.is_io(), "{e}");
    Ok(())
}

#[test]
fn testCopyOverridesExistingFileIfModified() -> TestResult {
    let ws = Workspace::new();
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    std::fs::write(os(&target), "TARGET FILE")?;
    touch_back(&target, 1000)?;
    Filesystem::new().copy(&source, &target, false)?;
    assert!(os(&target).exists());
    assert_eq!(contents(&target), b"SOURCE FILE");
    Ok(())
}

#[test]
fn testCopyDoesNotOverrideExistingFileByDefault() -> TestResult {
    let ws = Workspace::new();
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    std::fs::write(os(&target), "TARGET FILE")?;
    let time = touch_back(&source, 1000)?;
    touch_at(&target, time)?;
    Filesystem::new().copy(&source, &target, false)?;
    assert!(os(&target).exists());
    assert_eq!(contents(&target), b"TARGET FILE");
    Ok(())
}

#[test]
fn testCopyOverridesExistingFileIfForced() -> TestResult {
    let ws = Workspace::new();
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    std::fs::write(os(&target), "TARGET FILE")?;
    let time = touch_back(&source, 1000)?;
    touch_at(&target, time)?;
    Filesystem::new().copy(&source, &target, true)?;
    assert!(os(&target).exists());
    assert_eq!(contents(&target), b"SOURCE FILE");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testCopyWithOverrideWithReadOnlyTargetFails() -> TestResult {
    let ws = Workspace::new();
    if !modes_bind(&ws) {
        return Ok(()); // markTestSkipped: superuser
    }
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    std::fs::write(os(&target), "TARGET FILE")?;
    let time = touch_back(&source, 1000)?;
    touch_at(&target, time)?;
    Filesystem::new().chmod(&[&target], 0o444, 0)?;
    let e = Filesystem::new().copy(&source, &target, true).unwrap_err();
    assert!(e.is_io(), "{e}");
    Ok(())
}

#[test]
fn testCopyCreatesTargetDirectoryIfItDoesNotExist() -> TestResult {
    let ws = Workspace::new();
    let source = ws.join("/copy_source_file");
    let directory = ws.join("/directory");
    let target = ws.join("/directory/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    Filesystem::new().copy(&source, &target, false)?;
    assert!(os(&directory).is_dir());
    assert!(os(&target).exists());
    assert_eq!(contents(&target), b"SOURCE FILE");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testCopyShouldKeepExecutionPermission() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let ws = Workspace::new();
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    std::fs::set_permissions(os(&source), std::fs::Permissions::from_mode(0o745))?;
    Filesystem::new().copy(&source, &target, false)?;
    // upstream runs with umask(0)
    assert_eq!(perms(&target), 0o745 & !php::umask());
    Ok(())
}

#[cfg(unix)]
#[test]
fn testCopyShouldKeepRestrictivePermissions() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let ws = Workspace::new();
    let source = ws.join("/copy_source_file");
    let target = ws.join("/copy_target_file");
    std::fs::write(os(&source), "SOURCE FILE")?;
    std::fs::set_permissions(os(&source), std::fs::Permissions::from_mode(0o600))?;
    Filesystem::new().copy(&source, &target, false)?;
    assert_eq!(perms(&target), 0o600);
    Ok(())
}

#[test]
fn testRemoveCleansFilesAndDirectoriesIteratively() -> TestResult {
    let ws = Workspace::new();
    let base = ws.join("/directory/");
    std::fs::create_dir(os(&base))?;
    std::fs::create_dir(os(&ws.join("/directory/dir")))?;
    std::fs::write(os(&ws.join("/directory/file")), "")?;
    Filesystem::new().remove(&[&base])?;
    assert!(!os(&base).exists());
    Ok(())
}

#[test]
fn testRemoveCleansArrayOfFilesAndDirectories() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    let file = ws.join("/file");
    std::fs::create_dir(os(&dir))?;
    std::fs::write(os(&file), "")?;
    Filesystem::new().remove(&[&dir, &file])?;
    assert!(!os(&dir).exists());
    assert!(!os(&file).exists());
    Ok(())
}

#[test]
fn testRemoveCleansTraversableObjectOfFilesAndDirectories() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    let file = ws.join("/file");
    std::fs::create_dir(os(&dir))?;
    std::fs::write(os(&file), "")?;
    // new \ArrayObject([...]): the same list, iterated
    let files: Vec<&[u8]> = [dir.as_slice(), file.as_slice()].into_iter().collect();
    Filesystem::new().remove(&files)?;
    assert!(!os(&dir).exists());
    assert!(!os(&file).exists());
    Ok(())
}

#[test]
fn testRemoveIgnoresNonExistingFiles() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    let file = ws.join("/file");
    std::fs::create_dir(os(&dir))?;
    Filesystem::new().remove(&[&dir, &file])?;
    assert!(!os(&dir).exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn testRemoveThrowsExceptionOnPermissionDenied() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let ws = Workspace::new();
    if !modes_bind(&ws) {
        return Ok(()); // a superuser removes the file anyway
    }
    let base = ws.join("/dir_permissions");
    std::fs::create_dir(os(&base))?;
    let file = ws.join("/dir_permissions/file");
    std::fs::write(os(&file), "")?;
    std::fs::set_permissions(os(&base), std::fs::Permissions::from_mode(0o400))?;
    let result = Filesystem::new().remove(&[&file]);
    std::fs::set_permissions(os(&base), std::fs::Permissions::from_mode(0o777))?;
    let e = result.unwrap_err();
    assert!(e.is_io(), "{e}");
    let message = String::from_utf8_lossy(e.message()).into_owned();
    let expected = format!(
        "Failed to remove file \"{}\"",
        String::from_utf8_lossy(&file)
    );
    assert!(message.contains(&expected), "{message}");
    assert!(message.contains("Permission denied"), "{message}");
    Ok(())
}

/// `providePathsForIsAbsolutePath()` (the rows for `/`).
const IS_ABSOLUTE_PATH: &[(&str, bool)] = &[
    ("/var/lib", true),
    ("var/lib", false),
    ("../var/lib", false),
    ("", false),
];

#[test]
fn testIsAbsolutePath() {
    for (path, expected) in IS_ABSOLUTE_PATH {
        assert_eq!(
            Filesystem::new().is_absolute_path(path.as_bytes()),
            *expected,
            "{path}"
        );
    }
}

// symlink(), hardlink(), makePathRelative(), mirror().

fn touch(path: &[u8]) {
    std::fs::File::create(os(path)).expect("touch");
}

fn put(path: &[u8], content: &str) {
    std::fs::write(os(path), content).expect("file_put_contents");
}

#[cfg(unix)]
fn symlink(target: &[u8], link: &[u8]) {
    std::os::unix::fs::symlink(os(target), os(link)).expect("symlink");
}

#[cfg(unix)]
fn is_link(path: &[u8]) -> bool {
    std::fs::symlink_metadata(os(path)).is_ok_and(|m| m.file_type().is_symlink())
}

#[cfg(unix)]
fn readlink(path: &[u8]) -> Vec<u8> {
    php::readlink(path).expect("readlink")
}

fn exists(path: &[u8]) -> bool {
    Filesystem::new().exists(&[path]).expect("exists")
}

#[cfg(unix)]
#[test]
fn testSymlink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    // $file does not exist right now: creating "broken" links is a wanted feature
    Filesystem::new().symlink(&file, &link)?;

    assert!(is_link(&link));

    // Create the linked file AFTER creating the link
    touch(&file);

    assert_eq!(file, readlink(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testSymlinkIsOverwrittenIfPointsToDifferentTarget() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);
    symlink(&ws.real, &link);

    Filesystem::new().symlink(&file, &link)?;

    assert!(is_link(&link));
    assert_eq!(file, readlink(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testSymlinkIsNotOverwrittenIfAlreadyCreated() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);
    symlink(&file, &link);

    Filesystem::new().symlink(&file, &link)?;

    assert!(is_link(&link));
    assert_eq!(file, readlink(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testSymlinkCreatesTargetDirectoryIfItDoesNotExist() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link1 = ws.join("/dir/link");
    let link2 = ws.join("/dir/subdir/link");

    touch(&file);

    Filesystem::new().symlink(&file, &link1)?;
    Filesystem::new().symlink(&file, &link2)?;

    assert!(is_link(&link1));
    assert_eq!(file, readlink(&link1));
    assert!(is_link(&link2));
    assert_eq!(file, readlink(&link2));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testLink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);
    Filesystem::new().hardlink(&file, &[&link])?;

    assert!(os(&link).is_file());
    assert_eq!(php::fileinode(&file), php::fileinode(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testLinkIsOverwrittenIfPointsToDifferentTarget() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let file2 = ws.join("/file2");
    let link = ws.join("/link");

    touch(&file);
    touch(&file2);
    std::fs::hard_link(os(&file2), os(&link))?;

    Filesystem::new().hardlink(&file, &[&link])?;

    assert!(os(&link).is_file());
    assert_eq!(php::fileinode(&file), php::fileinode(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testLinkIsNotOverwrittenIfAlreadyCreated() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);
    std::fs::hard_link(os(&file), os(&link))?;

    Filesystem::new().hardlink(&file, &[&link])?;

    assert!(os(&link).is_file());
    assert_eq!(php::fileinode(&file), php::fileinode(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testLinkWithSeveralTargets() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link1 = ws.join("/link");
    let link2 = ws.join("/link2");

    touch(&file);

    Filesystem::new().hardlink(&file, &[&link1, &link2])?;

    assert!(os(&link1).is_file());
    assert_eq!(php::fileinode(&file), php::fileinode(&link1));
    assert!(os(&link2).is_file());
    assert_eq!(php::fileinode(&file), php::fileinode(&link2));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testLinkWithSameTarget() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    // practically same as testLinkIsNotOverwrittenIfAlreadyCreated
    Filesystem::new().hardlink(&file, &[&link, &link])?;

    assert!(os(&link).is_file());
    assert_eq!(php::fileinode(&file), php::fileinode(&link));
    Ok(())
}

#[rstest::rstest]
#[case(
    "/var/lib/symfony/src/Symfony/",
    "/var/lib/symfony/src/Symfony/Component",
    "../"
)]
#[case(
    "/var/lib/symfony/src/Symfony/",
    "/var/lib/symfony/src/Symfony/Component/",
    "../"
)]
#[case(
    "/var/lib/symfony/src/Symfony",
    "/var/lib/symfony/src/Symfony/Component",
    "../"
)]
#[case(
    "/var/lib/symfony/src/Symfony",
    "/var/lib/symfony/src/Symfony/Component/",
    "../"
)]
#[case(
    "/usr/lib/symfony/",
    "/var/lib/symfony/src/Symfony/Component",
    "../../../../../../usr/lib/symfony/"
)]
#[case("/var/lib/symfony/src/Symfony/", "/var/lib/symfony/", "src/Symfony/")]
#[case("/aa/bb", "/aa/bb", "./")]
#[case("/aa/bb", "/aa/bb/", "./")]
#[case("/aa/bb/", "/aa/bb", "./")]
#[case("/aa/bb/", "/aa/bb/", "./")]
#[case("/aa/bb/cc", "/aa/bb/cc/dd", "../")]
#[case("/aa/bb/cc", "/aa/bb/cc/dd/", "../")]
#[case("/aa/bb/cc/", "/aa/bb/cc/dd", "../")]
#[case("/aa/bb/cc/", "/aa/bb/cc/dd/", "../")]
#[case("/aa/bb/cc", "/aa", "bb/cc/")]
#[case("/aa/bb/cc", "/aa/", "bb/cc/")]
#[case("/aa/bb/cc/", "/aa", "bb/cc/")]
#[case("/aa/bb/cc/", "/aa/", "bb/cc/")]
#[case("/a/aab/bb", "/a/aa", "../aab/bb/")]
#[case("/a/aab/bb", "/a/aa/", "../aab/bb/")]
#[case("/a/aab/bb/", "/a/aa", "../aab/bb/")]
#[case("/a/aab/bb/", "/a/aa/", "../aab/bb/")]
#[case("/a/aab/bb/", "/", "a/aab/bb/")]
#[case("/a/aab/bb/", "/b/aab", "../../a/aab/bb/")]
#[case("/aab/bb", "/aa", "../aab/bb/")]
#[case("/aab", "/aa", "../aab/")]
#[case("/aa/bb/cc", "/aa/dd/..", "bb/cc/")]
#[case("/aa/../bb/cc", "/aa/dd/..", "../bb/cc/")]
#[case("/aa/bb/../../cc", "/aa/../dd/..", "cc/")]
#[case("/../aa/bb/cc", "/aa/dd/..", "bb/cc/")]
#[case("/../../aa/../bb/cc", "/aa/dd/..", "../bb/cc/")]
fn testMakePathRelative(
    #[case] end_path: &str,
    #[case] start_path: &str,
    #[case] expected_path: &str,
) -> TestResult {
    let path = Filesystem::new().make_path_relative(end_path.as_bytes(), start_path.as_bytes())?;

    assert_eq!(expected_path.as_bytes(), path.as_slice());
    Ok(())
}

#[track_caller]
fn expect_invalid_argument<T: std::fmt::Debug>(result: Result<T, Error>, message: &str) {
    let error = result.expect_err("an InvalidArgumentException");
    assert_eq!(error.class(), Class::InvalidArgument);
    assert_eq!(String::from_utf8_lossy(error.message()), message);
}

#[test]
fn testMakePathRelativeWithRelativeStartPath() {
    expect_invalid_argument(
        Filesystem::new().make_path_relative(
            b"/var/lib/symfony/",
            b"var/lib/symfony/src/Symfony/Component",
        ),
        "The start path \"var/lib/symfony/src/Symfony/Component\" is not absolute.",
    );
}

#[test]
fn testMakePathRelativeWithRelativeEndPath() {
    expect_invalid_argument(
        Filesystem::new().make_path_relative(
            b"var/lib/symfony/",
            b"/var/lib/symfony/src/Symfony/Component",
        ),
        "The end path \"var/lib/symfony/\" is not absolute.",
    );
}

#[test]
fn testMakePathRelativeWithExistingFile() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/foo/bar");
    std::fs::create_dir_all(os(&dir))?;
    let mut file = dir.clone();
    file.extend_from_slice(b"/test.txt");
    touch(&file);

    // File path must not get a trailing slash
    assert_eq!(
        b"foo/bar/test.txt".as_slice(),
        Filesystem::new().make_path_relative(&file, &ws.real)?
    );
    // Directory path must still get a trailing slash
    assert_eq!(
        b"foo/bar/".as_slice(),
        Filesystem::new().make_path_relative(&dir, &ws.real)?
    );
    Ok(())
}

fn mirror(origin: &[u8], target: &[u8], options: MirrorOptions) -> Result<(), Error> {
    Filesystem::new().mirror(origin, target, None, options)
}

fn delete(delete: bool) -> MirrorOptions {
    MirrorOptions {
        delete,
        ..MirrorOptions::default()
    }
}

#[test]
fn testMirrorCopiesFilesAndDirectoriesRecursively() -> TestResult {
    let ws = Workspace::new();
    let source_path = ws.join("/source/");
    let directory = ws.join("/source/directory/");
    let file1 = ws.join("/source/directory/file1");
    let file2 = ws.join("/source/file2");

    std::fs::create_dir(os(&source_path))?;
    std::fs::create_dir(os(&directory))?;
    put(&file1, "FILE1");
    put(&file2, "FILE2");

    let target_path = ws.join("/target/");

    mirror(&source_path, &target_path, MirrorOptions::default())?;

    assert!(os(&target_path).is_dir());
    assert!(os(&ws.join("/target/directory")).is_dir());
    assert_eq!(
        contents(&file1),
        contents(&ws.join("/target/directory/file1"))
    );
    assert_eq!(contents(&file2), contents(&ws.join("/target/file2")));

    Filesystem::new().remove(&[&file1])?;

    mirror(&source_path, &target_path, delete(false))?;
    assert!(exists(&ws.join("/target/directory/file1")));

    mirror(&source_path, &target_path, delete(true))?;
    assert!(!exists(&ws.join("/target/directory/file1")));

    put(&file1, "FILE1");

    mirror(&source_path, &target_path, delete(true))?;
    assert!(exists(&ws.join("/target/directory/file1")));

    Filesystem::new().remove(&[&directory])?;
    mirror(&source_path, &target_path, delete(true))?;
    assert!(!exists(&ws.join("/target/directory")));
    assert!(!exists(&ws.join("/target/directory/file1")));
    Ok(())
}

#[test]
fn testMirrorWithCustomIteratorAndDeleteOption() -> TestResult {
    let ws = Workspace::new();
    let source_path = ws.join("/source-with-a-longer-name/");
    let target_path = ws.join("/target/");

    std::fs::create_dir(os(&source_path))?;
    put(&ws.join("/source-with-a-longer-name/file1"), "FILE1");

    std::fs::create_dir(os(&target_path))?;
    put(&ws.join("/target/obsolete"), "OBSOLETE");

    let mut iterator = RecursiveDirectoryIterator::new(&source_path, false)?;

    Filesystem::new().mirror(
        &source_path,
        &target_path,
        Some(&mut iterator),
        delete(true),
    )?;

    assert_eq!(
        contents(&ws.join("/source-with-a-longer-name/file1")),
        b"FILE1"
    );
    assert_eq!(contents(&ws.join("/target/file1")), b"FILE1");
    assert!(!os(&ws.join("/target/obsolete")).exists());
    Ok(())
}

#[test]
fn testMirrorCreatesEmptyDirectory() -> TestResult {
    let ws = Workspace::new();
    let source_path = ws.join("/source/");

    std::fs::create_dir(os(&source_path))?;

    let target_path = ws.join("/target/");

    mirror(&source_path, &target_path, MirrorOptions::default())?;

    assert!(os(&target_path).is_dir());

    Filesystem::new().remove(&[&source_path])?;
    Ok(())
}

/// `source/file1` and the link `source/link1` to it.
#[cfg(unix)]
fn linked_file(ws: &Workspace) -> TestResult {
    std::fs::create_dir(os(&ws.join("/source/")))?;
    put(&ws.join("/source/file1"), "FILE1");
    symlink(&ws.join("/source/file1"), &ws.join("/source/link1"));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testMirrorCopiesLinks() -> TestResult {
    let ws = Workspace::new();
    linked_file(&ws)?;

    mirror(
        &ws.join("/source/"),
        &ws.join("/target/"),
        MirrorOptions::default(),
    )?;

    assert!(os(&ws.join("/target/")).is_dir());
    assert_eq!(
        contents(&ws.join("/source/file1")),
        contents(&ws.join("/target/link1"))
    );
    assert!(is_link(&ws.join("/target//link1")));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testMirrorCopiesLinksByFollowingSymlinks() -> TestResult {
    let ws = Workspace::new();
    linked_file(&ws)?;

    let options = MirrorOptions {
        follow_symlinks: Some(true),
        ..MirrorOptions::default()
    };
    mirror(&ws.join("/source/"), &ws.join("/target/"), options)?;

    assert!(os(&ws.join("/target/")).is_dir());
    assert_eq!(
        contents(&ws.join("/source/file1")),
        contents(&ws.join("/target/link1"))
    );
    assert!(!is_link(&ws.join("/target//link1")));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testMirrorCopyOnWindowsOptionTriggersDeprecation() -> TestResult {
    let ws = Workspace::new();
    linked_file(&ws)?;

    let options = MirrorOptions {
        copy_on_windows: Some(true),
        ..MirrorOptions::default()
    };
    let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
        mirror(&ws.join("/source/"), &ws.join("/target/"), options)
    });
    result?;
    assert_eq!(
        deprecations
            .iter()
            .map(|d| String::from_utf8_lossy(&d.message).into_owned())
            .collect::<Vec<_>>(),
        vec![
            "Since symfony/filesystem 8.1: Calling \"Symfony\\Component\\Filesystem\\Filesystem::mirror()\" with option \"copy_on_windows\" is deprecated, use option \"follow_symlinks\" instead."
                .to_owned()
        ]
    );

    assert!(os(&ws.join("/target/")).is_dir());
    assert_eq!(
        contents(&ws.join("/source/file1")),
        contents(&ws.join("/target/link1"))
    );
    assert!(!is_link(&ws.join("/target//link1")));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testMirrorFollowSymlinksOverridesCopyOnWindows() -> TestResult {
    let ws = Workspace::new();
    linked_file(&ws)?;

    let options = MirrorOptions {
        follow_symlinks: Some(false),
        copy_on_windows: Some(true),
        ..MirrorOptions::default()
    };
    let (result, _) = symfony_deprecation_contracts::collect(|| {
        mirror(&ws.join("/source/"), &ws.join("/target/"), options)
    });
    result?;

    assert!(os(&ws.join("/target/")).is_dir());
    assert_eq!(
        contents(&ws.join("/source/file1")),
        contents(&ws.join("/target/link1"))
    );
    assert!(is_link(&ws.join("/target//link1")));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testMirrorCopiesLinkedDirectoryContents() -> TestResult {
    let ws = Workspace::new();
    let source_path = ws.join("/source/");

    std::fs::create_dir_all(os(&ws.join("/source/nested/")))?;
    put(&ws.join("/source//nested/file1.txt"), "FILE1");
    // Note: We symlink directory, not file
    symlink(&ws.join("/source/nested"), &ws.join("/source/link1"));

    let target_path = ws.join("/target/");

    mirror(&source_path, &target_path, MirrorOptions::default())?;

    assert!(os(&target_path).is_dir());
    assert_eq!(
        contents(&ws.join("/source//nested/file1.txt")),
        contents(&ws.join("/target/link1/file1.txt"))
    );
    assert!(is_link(&ws.join("/target//link1")));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testMirrorCopiesRelativeLinkedContents() -> TestResult {
    let ws = Workspace::new();
    let source_path = ws.join("/source/");

    std::fs::create_dir_all(os(&ws.join("/source/nested/")))?;
    put(&ws.join("/source//nested/file1.txt"), "FILE1");
    // Note: Create relative symlink (upstream: chdir($sourcePath),
    // symlink('nested', 'link1'))
    symlink(b"nested", &ws.join("/source/link1"));

    let target_path = ws.join("/target/");

    mirror(&source_path, &target_path, MirrorOptions::default())?;

    assert!(os(&target_path).is_dir());
    assert_eq!(
        contents(&ws.join("/source//nested/file1.txt")),
        contents(&ws.join("/target/link1/file1.txt"))
    );
    assert!(is_link(&ws.join("/target//link1")));
    assert_eq!(b"nested".as_slice(), readlink(&ws.join("/target//link1")));
    Ok(())
}

/// The process's working directory is shared by the tests: those that
/// change it take this lock.
static CWD: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `chdir($dir)`, `f()`, `chdir($oldPath)`.
fn in_dir<R>(dir: &[u8], f: impl FnOnce() -> R) -> R {
    let _guard = CWD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let old_path = std::env::current_dir().expect("getcwd");
    std::env::set_current_dir(os(dir)).expect("chdir");
    let result = f();
    std::env::set_current_dir(old_path).expect("chdir");
    result
}

#[test]
fn testMirrorContentsWithSameNameAsSourceOrTargetWithoutDeleteOption() -> TestResult {
    let ws = Workspace::new();
    let source_path = ws.join("/source/");

    std::fs::create_dir(os(&source_path))?;
    touch(&ws.join("/source/source"));
    touch(&ws.join("/source/target"));

    let target_path = ws.join("/target/");

    in_dir(&ws.real, || {
        mirror(b"source", &target_path, MirrorOptions::default())
    })?;

    assert!(os(&target_path).is_dir());
    assert!(os(&ws.join("/target/source")).exists());
    assert!(os(&ws.join("/target/target")).exists());
    Ok(())
}

#[test]
fn testMirrorContentsWithSameNameAsSourceOrTargetWithDeleteOption() -> TestResult {
    let ws = Workspace::new();
    let source_path = ws.join("/source/");

    std::fs::create_dir(os(&source_path))?;
    touch(&ws.join("/source/source"));

    let target_path = ws.join("/target/");

    std::fs::create_dir(os(&target_path))?;
    touch(&ws.join("/target/source"));
    touch(&ws.join("/target/target"));

    in_dir(&ws.real, || mirror(b"source", b"target", delete(true)))?;

    assert!(os(&target_path).is_dir());
    assert!(os(&ws.join("/target/source")).exists());
    assert!(!os(&ws.join("/target/target")).exists());
    Ok(())
}

#[test]
fn testMirrorAvoidCopyingTargetDirectoryIfInSourceDirectory() -> TestResult {
    let ws = Workspace::new();
    let source_path = ws.join("/source/");
    let directory = ws.join("/source/directory/");
    let file1 = ws.join("/source/directory/file1");
    let file2 = ws.join("/source/file2");

    std::fs::create_dir(os(&source_path))?;
    std::fs::create_dir(os(&directory))?;
    put(&file1, "FILE1");
    put(&file2, "FILE2");

    let target_path = ws.join("/source/target/");

    if cfg!(unix) {
        Filesystem::new().symlink(&target_path, &ws.join("/source/target_simlink"))?;
    }

    mirror(&source_path, &target_path, delete(true))?;

    assert!(exists(&target_path));
    assert!(exists(&ws.join("/source/target/directory")));

    assert_eq!(
        contents(&file1),
        contents(&ws.join("/source/target/directory/file1"))
    );
    assert_eq!(contents(&file2), contents(&ws.join("/source/target/file2")));

    assert!(!exists(&ws.join("/source/target/target_simlink")));
    assert!(!exists(&ws.join("/source/target/target")));
    Ok(())
}

#[test]
fn testMirrorFromSubdirectoryInToParentDirectory() -> TestResult {
    let ws = Workspace::new();
    let target_path = ws.join("/foo/");
    let source_path = ws.join("/foo/bar/");
    let file1 = ws.join("/foo/bar/file1");
    let file2 = ws.join("/foo/bar/file2");

    Filesystem::new().mkdir(&source_path, 0o777)?;
    put(&file1, "FILE1");
    put(&file2, "FILE2");

    mirror(&source_path, &target_path, MirrorOptions::default())?;

    assert_eq!(contents(&file1), contents(&ws.join("/foo/file1")));
    Ok(())
}

// mkdir(), touch(), exists(), chmod() recursive, chown(), chgrp(),
// rename(), readlink(), appendToFile(), tempnam() with a suffix and the
// rest of dumpFile(), readFile() and remove().

#[test]
fn testMkdirCreatesDirectoriesRecursively() -> TestResult {
    let ws = Workspace::new();
    let directory = ws.join("/directory/sub_directory");

    Filesystem::new().mkdir(&directory, 0o777)?;

    assert!(os(&directory).is_dir());
    Ok(())
}

#[test]
fn testMkdirCreatesDirectoriesFromArray() -> TestResult {
    let ws = Workspace::new();
    let directories = [ws.join("/1"), ws.join("/2"), ws.join("/3")];
    let directories: Vec<&[u8]> = directories.iter().map(Vec::as_slice).collect();

    Filesystem::new().mkdir_many(&directories, 0o777)?;

    assert!(os(&ws.join("/1")).is_dir());
    assert!(os(&ws.join("/2")).is_dir());
    assert!(os(&ws.join("/3")).is_dir());
    Ok(())
}

/// An `ArrayObject` of paths is a list here.
#[test]
fn testMkdirCreatesDirectoriesFromTraversableObject() -> TestResult {
    let ws = Workspace::new();
    let directories = [ws.join("/1"), ws.join("/2"), ws.join("/3")];
    let directories: Vec<&[u8]> = directories.iter().map(Vec::as_slice).collect();

    Filesystem::new().mkdir_many(&directories, 0o777)?;

    assert!(os(&ws.join("/1")).is_dir());
    assert!(os(&ws.join("/2")).is_dir());
    assert!(os(&ws.join("/3")).is_dir());
    Ok(())
}

#[test]
fn testMkdirCreatesDirectoriesFails() {
    let ws = Workspace::new();
    let dir = ws.join("/2");

    put(&dir, "");

    let e = Filesystem::new().mkdir(&dir, 0o777).unwrap_err();
    assert!(e.is_io(), "{e}");
}

#[test]
fn testTouchCreatesEmptyFile() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/1");

    Filesystem::new().touch(&[&file], None, None)?;

    assert!(exists(&file));
    Ok(())
}

#[test]
fn testTouchFails() {
    let ws = Workspace::new();
    let file = ws.join("/1/2");

    let e = Filesystem::new().touch(&[&file], None, None).unwrap_err();
    assert!(e.is_io(), "{e}");
}

#[test]
fn testTouchCreatesEmptyFilesFromArray() -> TestResult {
    let ws = Workspace::new();
    let files = [ws.join("/1"), ws.join("/2"), ws.join("/3")];
    let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();

    Filesystem::new().touch(&files, None, None)?;

    assert!(exists(&ws.join("/1")));
    assert!(exists(&ws.join("/2")));
    assert!(exists(&ws.join("/3")));
    Ok(())
}

/// An `ArrayObject` of paths is a list here.
#[test]
fn testTouchCreatesEmptyFilesFromTraversableObject() -> TestResult {
    let ws = Workspace::new();
    let files = [ws.join("/1"), ws.join("/2"), ws.join("/3")];
    let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();

    Filesystem::new().touch(&files, None, None)?;

    assert!(exists(&ws.join("/1")));
    assert!(exists(&ws.join("/2")));
    assert!(exists(&ws.join("/3")));
    Ok(())
}

#[test]
fn testTouchWithZeroTimestamp() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/1");

    Filesystem::new().touch(&[&file], Some(0), None)?;

    assert_eq!(Some(0), php::filemtime(&file));
    Ok(())
}

#[test]
fn testFilesExists() {
    let ws = Workspace::new();
    let base_path = ws.join("/directory/");

    std::fs::create_dir(os(&base_path)).expect("mkdir");
    touch(&ws.join("/directory/file1"));
    std::fs::create_dir(os(&ws.join("/directory/folder"))).expect("mkdir");

    assert!(exists(&ws.join("/directory/file1")));
    assert!(exists(&ws.join("/directory/folder")));
}

/// Upstream creates the file with `TYPE NUL` first; the length check
/// throws before the file is looked at, so it is not created here.
#[cfg(windows)]
#[test]
fn testFilesExistsFails() {
    let ws = Workspace::new();
    let mut base_path = ws.real.clone();
    base_path.extend_from_slice(b"\\directory\\");
    let max_path_length = symfony_filesystem::filesystem::PHP_MAXPATHLEN - 2;

    let mut path = base_path.clone();
    path.extend(std::iter::repeat_n(
        b'T',
        max_path_length - base_path.len() + 1,
    ));
    let e = Filesystem::new().exists(&[&path]).unwrap_err();
    assert!(e.is_io(), "{e}");
}

/// An `ArrayObject` of paths is a list here.
#[test]
fn testFilesExistsTraversableObjectOfFilesAndDirectories() -> TestResult {
    let ws = Workspace::new();

    std::fs::create_dir(os(&ws.join("/dir")))?;
    touch(&ws.join("/file"));

    let files = [ws.join("/dir"), ws.join("/file")];
    let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();

    assert!(Filesystem::new().exists(&files)?);
    Ok(())
}

/// An `ArrayObject` of paths is a list here.
#[test]
fn testFilesNotExistsTraversableObjectOfFilesAndDirectories() -> TestResult {
    let ws = Workspace::new();

    std::fs::create_dir(os(&ws.join("/dir")))?;
    touch(&ws.join("/file"));
    touch(&ws.join("/file2"));

    let files = [ws.join("/dir"), ws.join("/file"), ws.join("/file2")];
    let files: Vec<&[u8]> = files.iter().map(Vec::as_slice).collect();

    std::fs::remove_file(os(&ws.join("/file")))?;

    assert!(!Filesystem::new().exists(&files)?);
    Ok(())
}

#[test]
fn testInvalidFileNotExists() {
    let ws = Workspace::new();
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    assert!(!exists(&ws.join(&format!("/directory/{time}"))));
}

#[cfg(unix)]
#[test]
fn testChmodChangesModeOfTraversableFileObject() -> TestResult {
    let ws = Workspace::new();
    let directory = ws.join("/directory");
    let file = ws.join("/file");

    std::fs::create_dir(os(&directory))?;
    touch(&file);

    Filesystem::new().chmod(&[&directory, &file], 0o753, 0)?;

    assert_eq!(0o753, perms(&file));
    assert_eq!(0o753, perms(&directory));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChmodRecursive() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    touch(&file);

    Filesystem::new().chmod_recursive(&[&file], 0o400, 0)?;
    Filesystem::new().chmod_recursive(&[&dir], 0o753, 0)?;

    assert_eq!(0o753, perms(&dir));
    assert_eq!(0o753, perms(&file));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChmodChangesZeroModeOnSubdirectoriesOnRecursive() -> TestResult {
    let ws = Workspace::new();
    let directory = ws.join("/directory");
    let subdirectory = ws.join("/directory/subdirectory");

    std::fs::create_dir(os(&directory))?;
    std::fs::create_dir(os(&subdirectory))?;
    Filesystem::new().chmod(&[&subdirectory], 0, 0)?;

    Filesystem::new().chmod_recursive(&[&directory], 0o753, 0)?;

    assert_eq!(0o753, perms(&subdirectory));
    Ok(())
}

/// `fileowner()` (a link followed).
#[cfg(unix)]
fn get_file_owner_id(path: &[u8]) -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(os(path)).expect("stat").uid()
}

/// `posix_getpwuid(fileowner())['name']`.
#[cfg(unix)]
fn get_file_owner(path: &[u8]) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    uzers::get_user_by_uid(get_file_owner_id(path))
        .expect("posix_getpwuid")
        .name()
        .as_bytes()
        .to_vec()
}

/// `filegroup()` (a link followed).
#[cfg(unix)]
fn get_file_group_id(path: &[u8]) -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(os(path)).expect("stat").gid()
}

/// `posix_getgrgid(filegroup())['name']`.
#[cfg(unix)]
fn get_file_group(path: &[u8]) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    uzers::get_group_by_gid(get_file_group_id(path))
        .expect("posix_getgrgid")
        .name()
        .as_bytes()
        .to_vec()
}

/// `'user'.time().random_int(1000, 9999)`: a name nobody has.
#[cfg(unix)]
fn unknown_name() -> Vec<u8> {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!(
        "user{time}{}",
        1000 + COUNTER.fetch_add(1, Ordering::SeqCst) % 9000
    )
    .into_bytes()
}

#[cfg(unix)]
#[test]
fn testChownById() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;

    let owner_id = get_file_owner_id(&dir);
    Filesystem::new().chown(&[&dir], Owner::Id(owner_id), false)?;

    assert_eq!(owner_id, get_file_owner_id(&dir));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChownRecursiveById() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    touch(&file);

    let owner_id = get_file_owner_id(&dir);
    Filesystem::new().chown(&[&dir], Owner::Id(owner_id), true)?;

    assert_eq!(owner_id, get_file_owner_id(&file));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChownByName() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;

    let owner = get_file_owner(&dir);
    Filesystem::new().chown(&[&dir], Owner::Name(&owner), false)?;

    assert_eq!(owner, get_file_owner(&dir));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChownRecursiveByName() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    touch(&file);

    let owner = get_file_owner(&dir);
    Filesystem::new().chown(&[&dir], Owner::Name(&owner), true)?;

    assert_eq!(owner, get_file_owner(&file));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChownSymlink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().symlink(&file, &link)?;

    let owner = get_file_owner(&link);
    Filesystem::new().chown(&[&link], Owner::Name(&owner), false)?;

    assert_eq!(owner, get_file_owner(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChownLink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().hardlink(&file, &[&link])?;

    let owner = get_file_owner(&link);
    Filesystem::new().chown(&[&link], Owner::Name(&owner), false)?;

    assert_eq!(owner, get_file_owner(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChownSymlinkFails() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().symlink(&file, &link)?;

    let name = unknown_name();
    let e = Filesystem::new()
        .chown(&[&link], Owner::Name(&name), false)
        .unwrap_err();
    assert!(e.is_io(), "{e}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChownLinkFails() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().hardlink(&file, &[&link])?;

    let name = unknown_name();
    let e = Filesystem::new()
        .chown(&[&link], Owner::Name(&name), false)
        .unwrap_err();
    assert!(e.is_io(), "{e}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChownFail() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;

    let name = unknown_name();
    let e = Filesystem::new()
        .chown(&[&dir], Owner::Name(&name), false)
        .unwrap_err();
    assert!(e.is_io(), "{e}");
    assert_eq!(
        format!(
            "Failed to chown file \"{}\": chown(): Unable to find uid for {}",
            String::from_utf8_lossy(&dir),
            String::from_utf8_lossy(&name)
        )
        .as_bytes(),
        e.message()
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpById() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;

    let group_id = get_file_group_id(&dir);
    Filesystem::new().chgrp(&[&dir], Owner::Id(group_id), false)?;

    assert_eq!(group_id, get_file_group_id(&dir));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpRecursive() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    touch(&file);

    let group = get_file_group(&dir);
    Filesystem::new().chgrp(&[&dir], Owner::Name(&group), true)?;

    assert_eq!(group, get_file_group(&file));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpByName() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;

    let group = get_file_group(&dir);
    Filesystem::new().chgrp(&[&dir], Owner::Name(&group), false)?;

    assert_eq!(group, get_file_group(&dir));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpSymlinkByName() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().symlink(&file, &link)?;

    let group = get_file_group(&link);
    Filesystem::new().chgrp(&[&link], Owner::Name(&group), false)?;

    assert_eq!(group, get_file_group(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpSymlinkById() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().symlink(&file, &link)?;

    let group_id = get_file_group_id(&link);
    Filesystem::new().chgrp(&[&link], Owner::Id(group_id), false)?;

    assert_eq!(group_id, get_file_group_id(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpLink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().hardlink(&file, &[&link])?;

    let group = get_file_group(&link);
    Filesystem::new().chgrp(&[&link], Owner::Name(&group), false)?;

    assert_eq!(group, get_file_group(&link));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpSymlinkFails() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().symlink(&file, &link)?;

    let name = unknown_name();
    let e = Filesystem::new()
        .chgrp(&[&link], Owner::Name(&name), false)
        .unwrap_err();
    assert!(e.is_io(), "{e}");
    assert_eq!(
        format!(
            "Failed to chgrp file \"{}\": lchgrp(): Unable to find gid for {}",
            String::from_utf8_lossy(&link),
            String::from_utf8_lossy(&name)
        )
        .as_bytes(),
        e.message()
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpLinkFails() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");

    touch(&file);

    Filesystem::new().hardlink(&file, &[&link])?;

    let name = unknown_name();
    let e = Filesystem::new()
        .chgrp(&[&link], Owner::Name(&name), false)
        .unwrap_err();
    assert!(e.is_io(), "{e}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testChgrpFail() -> TestResult {
    let ws = Workspace::new();
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;

    let name = unknown_name();
    let e = Filesystem::new()
        .chgrp(&[&dir], Owner::Name(&name), false)
        .unwrap_err();
    assert!(e.is_io(), "{e}");
    Ok(())
}

#[test]
fn testRename() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let new_path = ws.join("/new_file");
    touch(&file);

    Filesystem::new().rename(&file, &new_path, false)?;

    assert!(!exists(&file));
    assert!(exists(&new_path));
    Ok(())
}

#[test]
fn testRenameThrowsExceptionIfTargetAlreadyExists() {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let new_path = ws.join("/new_file");

    touch(&file);
    touch(&new_path);

    let e = Filesystem::new()
        .rename(&file, &new_path, false)
        .unwrap_err();
    assert!(e.is_io(), "{e}");
}

#[test]
fn testRenameOverwritesTheTargetIfItAlreadyExists() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let new_path = ws.join("/new_file");

    touch(&file);
    touch(&new_path);

    Filesystem::new().rename(&file, &new_path, true)?;

    assert!(!exists(&file));
    assert!(exists(&new_path));
    Ok(())
}

#[test]
fn testRenameThrowsExceptionOnError() {
    let ws = Workspace::new();
    let file = ws.join("/does-not-exist");
    let new_path = ws.join("/new_file");

    let e = Filesystem::new()
        .rename(&file, &new_path, false)
        .unwrap_err();
    assert!(e.is_io(), "{e}");
}

/// `testLink`'s hard link, then removed (upstream's `#[Depends]`).
#[cfg(unix)]
#[test]
fn testRemoveLink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");
    touch(&file);
    Filesystem::new().hardlink(&file, &[&link])?;

    Filesystem::new().remove(&[&link])?;

    assert!(!os(&link).is_file());
    Ok(())
}

/// `testSymlink`'s link, then removed (upstream's `#[Depends]`).
#[cfg(unix)]
#[test]
fn testRemoveSymlink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link = ws.join("/link");
    Filesystem::new().symlink(&file, &link)?;
    touch(&file);

    Filesystem::new().remove(&[&link])?;

    assert!(!is_link(&link));
    assert!(!os(&link).is_file());
    assert!(!os(&link).is_dir());
    Ok(())
}

#[cfg(unix)]
#[test]
fn testRemoveCleansInvalidLinks() -> TestResult {
    let ws = Workspace::new();
    let base_path = ws.join("/directory/");

    std::fs::create_dir(os(&base_path))?;
    std::fs::create_dir(os(&ws.join("/directory/dir")))?;
    // create symlink to nonexistent file
    let _ = std::os::unix::fs::symlink(
        os(&ws.join("/directory/file")),
        os(&ws.join("/directory/file-link")),
    );

    // create symlink to dir using trailing forward slash
    Filesystem::new().symlink(&ws.join("/directory/dir/"), &ws.join("/directory/dir-link"))?;
    assert!(os(&ws.join("/directory/dir-link")).is_dir());

    // create symlink to nonexistent dir
    std::fs::remove_dir(os(&ws.join("/directory/dir")))?;
    assert!(!os(&ws.join("/directory/dir-link")).is_dir());

    Filesystem::new().remove(&[&base_path])?;

    assert!(!exists(&base_path));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testReadRelativeLink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link1 = ws.join("/dir/link");
    let link2 = ws.join("/dir/link2");
    touch(&file);

    Filesystem::new().symlink(b"../file", &link1)?;
    Filesystem::new().symlink(b"link", &link2)?;

    let fs = Filesystem::new();
    assert_eq!(Some(b"../file".to_vec()), fs.readlink(&link1));
    assert_eq!(Some(b"link".to_vec()), fs.readlink(&link2));
    assert_eq!(Some(file.clone()), fs.readlink_canonical(&link1)?);
    assert_eq!(Some(file.clone()), fs.readlink_canonical(&link2)?);
    assert_eq!(Some(file.clone()), fs.readlink_canonical(&file)?);
    Ok(())
}

#[cfg(unix)]
#[test]
fn testReadAbsoluteLink() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    let link1 = ws.join("/dir/link");
    let link2 = ws.join("/dir/link2");
    touch(&file);

    Filesystem::new().symlink(&file, &link1)?;
    Filesystem::new().symlink(&link1, &link2)?;

    let fs = Filesystem::new();
    assert_eq!(Some(file.clone()), fs.readlink(&link1));

    assert_eq!(Some(link1.clone()), fs.readlink(&link2));
    assert_eq!(Some(file.clone()), fs.readlink_canonical(&link1)?);
    assert_eq!(Some(file.clone()), fs.readlink_canonical(&link2)?);
    assert_eq!(Some(file.clone()), fs.readlink_canonical(&file)?);
    Ok(())
}

#[cfg(unix)]
#[test]
fn testReadBrokenLink() -> TestResult {
    let ws = Workspace::new();
    let file = symfony_filesystem::Path::join(&[&ws.real, b"file"])?;
    let link = symfony_filesystem::Path::join(&[&ws.real, b"link"])?;

    touch(&file);
    Filesystem::new().symlink(&file, &link)?;
    Filesystem::new().remove(&[&file])?;

    let fs = Filesystem::new();
    assert_eq!(
        Some(file.clone()),
        fs.readlink(&link)
            .map(|l| symfony_filesystem::Path::normalize(&l))
    );
    assert_eq!(None, fs.readlink_canonical(&link)?);

    touch(&file);
    assert_eq!(
        Some(file.clone()),
        fs.readlink_canonical(&link)?
            .map(|l| symfony_filesystem::Path::normalize(&l))
    );
    Ok(())
}

#[test]
fn testReadLinkDefaultPathDoesNotExist() {
    let ws = Workspace::new();
    assert_eq!(None, Filesystem::new().readlink(&ws.join("/invalid")));
}

#[test]
fn testReadLinkDefaultPathNotLink() {
    let ws = Workspace::new();
    let file = ws.join("/file");
    touch(&file);

    assert_eq!(None, Filesystem::new().readlink(&file));
}

#[test]
fn testReadLinkCanonicalizePath() -> TestResult {
    let ws = Workspace::new();
    let file = ws.join("/file");
    std::fs::create_dir(os(&ws.join("/dir")))?;
    touch(&file);

    let canonical = Filesystem::new().readlink_canonical(&ws.join("/dir/../file"))?;
    assert_eq!(
        Some(symfony_finder::fs::realpath(&file).expect("realpath")),
        canonical
    );
    Ok(())
}

#[test]
fn testReadLinkCanonicalizedPathDoesNotExist() -> TestResult {
    let ws = Workspace::new();
    assert_eq!(
        None,
        Filesystem::new().readlink_canonical(&ws.join("invalid"))?
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn testReadUnreadableFile() -> TestResult {
    let ws = Workspace::new();
    if !modes_bind(&ws) {
        return Ok(()); // markAsSkippedIfChmodIsMissing: superuser
    }
    let filename = ws.join("/unreadable.txt");
    put(&filename, "Hello World");
    Filesystem::new().chmod(&[&filename], 0, 0)?;

    expect_io(
        Filesystem::new().read_file(&filename),
        "Failed to read file \".+/unreadable.txt\": file_get_contents(.+/unreadable.txt): Failed to open stream: Permission denied",
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn testDumpKeepsExistingPermissionsWhenOverwritingAnExistingFile() -> TestResult {
    let ws = Workspace::new();
    let filename = ws.join("/foo.txt");
    put(&filename, "FOO BAR");
    Filesystem::new().chmod(&[&filename], 0o745, 0)?;

    Filesystem::new().dump_file(&filename, b"bar")?;

    assert_eq!(0o745, perms(&filename));
    Ok(())
}

/// Upstream dumps onto its own `Tests/Fixtures` directory and compares
/// `scandir(__DIR__)`; here a directory in the workspace.
#[test]
fn testDumpRemovesTmpFilesOnFailure() {
    let ws = Workspace::new();
    std::fs::create_dir(os(&ws.join("/Fixtures"))).expect("mkdir");
    let scandir = || {
        let mut names: Vec<_> = std::fs::read_dir(&ws.path)
            .expect("scandir")
            .map(|e| e.expect("entry").file_name())
            .collect();
        names.sort();
        names
    };
    let expected = scandir();

    let e = Filesystem::new()
        .dump_file(&ws.join("/Fixtures"), b"bar")
        .unwrap_err();
    assert!(e.is_io(), "{e}");
    assert_eq!(expected, scandir());
}

/// The path is joined with `/`, the separator of this port (upstream
/// joins with `DIRECTORY_SEPARATOR`, `\` there).
#[cfg(windows)]
#[test]
fn testDumpToProtectedDirectory() -> TestResult {
    let user_profile_path =
        std::env::var("USERPROFILE").map_err(|_| "Failed to retrieve user profile path.")?;
    if !std::path::Path::new(&user_profile_path).is_dir() {
        return Err("Failed to retrieve user profile path.".into());
    }

    let target_path = format!(
        "{}/Downloads/__test_file.ext",
        user_profile_path.replace('\\', "/")
    );
    let target = target_path.as_bytes();

    let result = (|| -> TestResult {
        assert!(!exists(target));
        Filesystem::new().dump_file(target, b"foobar")?;
        assert!(exists(target));
        Ok(())
    })();
    Filesystem::new().remove(&[target])?;
    result
}

#[test]
fn testAppendToFile() -> TestResult {
    let ws = Workspace::new();
    let filename = ws.join("/foo/bar.txt");

    Filesystem::new().dump_file(&filename, b"foo")?;

    Filesystem::new().append_to_file(&filename, b"bar", false)?;

    assert!(exists(&filename));
    assert_eq!(b"foobar".to_vec(), contents(&filename));

    #[cfg(unix)]
    assert_eq!(0o666 & !php::umask(), perms(&filename));
    Ok(())
}

#[test]
fn testAppendToFileWithScheme() -> TestResult {
    let ws = Workspace::new();
    let mut filename = b"file://".to_vec();
    filename.extend_from_slice(&ws.join("/foo/baz.txt"));
    Filesystem::new().dump_file(&filename, b"foo")?;

    Filesystem::new().append_to_file(&filename, b"bar", false)?;

    assert!(exists(&filename));
    assert_eq!(b"foobar".to_vec(), contents(&ws.join("/foo/baz.txt")));
    Ok(())
}

#[test]
fn testAppendToFileCreateTheFileIfNotExists() -> TestResult {
    let ws = Workspace::new();
    let filename = ws.join("/foo/bar.txt");

    Filesystem::new().append_to_file(&filename, b"bar", false)?;

    #[cfg(unix)]
    assert_eq!(0o666 & !php::umask(), perms(&filename));

    assert!(exists(&filename));
    assert_eq!(b"bar".to_vec(), contents(&filename));
    Ok(())
}

#[cfg(unix)]
#[test]
fn testAppendToFileFollowsSymlink() -> TestResult {
    let ws = Workspace::new();
    let filename = ws.join("/foo.txt");
    put(&filename, "foo");
    let linkname_a = ws.join("/bar.txt");
    let linkname_b = ws.join("/baz.txt");
    let fs = Filesystem::new();
    fs.symlink(&filename, &linkname_a)?;
    fs.symlink(&linkname_a, &linkname_b)?;

    fs.append_to_file(&linkname_a, b"bar", false)?;
    fs.append_to_file(&linkname_b, b"baz", false)?;

    assert!(exists(&filename));
    assert!(exists(&linkname_a));
    assert!(exists(&linkname_b));
    assert_eq!(b"foobarbaz".to_vec(), contents(&filename));
    assert_eq!(b"foobarbaz".to_vec(), contents(&linkname_a));
    assert_eq!(b"foobarbaz".to_vec(), contents(&linkname_b));

    fs.remove(&[&filename])?;
    fs.append_to_file(&linkname_b, b"foo", false)?;
    fs.append_to_file(&linkname_a, b"bar", false)?;

    assert!(exists(&filename));
    assert_eq!(b"foobar".to_vec(), contents(&filename));
    assert_eq!(b"foobar".to_vec(), contents(&linkname_a));
    assert_eq!(b"foobar".to_vec(), contents(&linkname_b));
    Ok(())
}

#[test]
fn testTempnamWithHTTPSchemeFails() {
    let ws = Workspace::new();
    let mut dirname = b"http://".to_vec();
    dirname.extend_from_slice(&ws.real);

    // The http:// scheme is read-only
    let e = Filesystem::new().tempnam(&dirname, b"bar").unwrap_err();
    assert!(e.is_io(), "{e}");
}

#[test]
fn testTempnamWithSuffix() -> TestResult {
    let ws = Workspace::new();
    let filename = Filesystem::new().tempnam_with_suffix(&ws.real, b"foo", b".bar")?;
    assert!(filename.ends_with(b".bar"));
    assert!(exists(&filename));
    Ok(())
}

#[test]
fn testTempnamWithSuffix0() -> TestResult {
    let ws = Workspace::new();
    let filename = Filesystem::new().tempnam_with_suffix(&ws.real, b"foo", b"0")?;
    assert!(filename.ends_with(b"0"));
    assert!(exists(&filename));
    Ok(())
}

/// Upstream sets the umask to 0o022 first; Rust cannot set it safely, so
/// the umask the tests run with stands in, and stays unchanged.
#[cfg(unix)]
#[test]
fn testTempnamWithSuffixIsPrivate() -> TestResult {
    let ws = Workspace::new();
    let old_umask = php::umask();
    let filename = Filesystem::new().tempnam_with_suffix(&ws.real, b"foo", b".txt")?;

    assert!(exists(&filename));
    assert_eq!(0o600, perms(&filename));
    assert_eq!(old_umask, php::umask());
    Ok(())
}
