//! FilesystemTest.php at symfony/filesystem v8.1.9: the tests of the
//! ported subset (`dumpFile()`, `readFile()`, `chmod()`, `tempnam()`,
//! `copy()`, `remove()`, `symlink()`, `hardlink()`, `makePathRelative()`,
//! `mirror()`). Tests that `chdir()` take a lock around the change, as the
//! working directory is the process's. `mirror()`'s custom iterator is
//! the port's `RecursiveDirectoryIterator` walk.
//! Names and assertions are PHPUnit's. The workspace is a private
//! temporary directory (`FilesystemTestCase::setUp()`). Rust cannot set the
//! process umask safely, so testDumpFile expects `0666 & ~umask()` for
//! the umask the tests run with, where upstream sets it to 0o002 first.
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
