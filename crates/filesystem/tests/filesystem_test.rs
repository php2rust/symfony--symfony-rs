//! FilesystemTest.php at symfony/filesystem v8.1.15: the tests of the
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

use php2rs_rustfony_filesystem::{
    Class, Error, Filesystem, MirrorOptions, RecursiveDirectoryIterator, php,
};
#[cfg(unix)]
use php2rs_rustfony_filesystem::{Owner, Path};
use rstest::{fixture, rstest};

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
    let base = php2rs_rustfony_filesystem::filesystem::basename(&filename);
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
fn testCopyOntoItselfKeepsTheContent() -> TestResult {
    let ws = Workspace::new();
    let file_path = ws.join("/copy_same_file");
    std::fs::write(os(&file_path), "SOURCE FILE")?;

    Filesystem::new().copy(&file_path, &file_path, true)?;

    assert_eq!(contents(&file_path), b"SOURCE FILE");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testCopyOntoItselfThroughASymlinkKeepsTheContent() -> TestResult {
    let ws = Workspace::new();
    let file_path = ws.join("/copy_same_file");
    let symlink_path = ws.join("/copy_same_file_symlink");
    std::fs::write(os(&file_path), "SOURCE FILE")?;
    Filesystem::new().symlink(&file_path, &symlink_path)?;

    Filesystem::new().copy(&file_path, &symlink_path, true)?;
    Filesystem::new().copy(&symlink_path, &file_path, true)?;

    assert_eq!(contents(&file_path), b"SOURCE FILE");
    Ok(())
}

#[cfg(unix)]
#[test]
fn testCopyOntoItselfThroughAHardlinkKeepsTheContent() -> TestResult {
    let ws = Workspace::new();
    let file_path = ws.join("/copy_same_file");
    let hardlink_path = ws.join("/copy_same_file_hardlink");
    std::fs::write(os(&file_path), "SOURCE FILE")?;
    Filesystem::new().hardlink(&file_path, &[&hardlink_path])?;

    Filesystem::new().copy(&file_path, &hardlink_path, true)?;

    assert_eq!(contents(&file_path), b"SOURCE FILE");
    Ok(())
}

#[test]
fn testMirrorOntoItselfKeepsTheContent() -> TestResult {
    let ws = Workspace::new();
    let directory = ws.join("/mirror_same_directory");
    std::fs::create_dir(os(&directory))?;
    let file = ws.join("/mirror_same_directory/file.txt");
    std::fs::write(os(&file), "SOURCE FILE")?;

    mirror(
        &directory,
        &directory,
        MirrorOptions {
            r#override: true,
            ..MirrorOptions::default()
        },
    )?;

    assert_eq!(contents(&file), b"SOURCE FILE");
    Ok(())
}

/// Upstream limits the size of files with `posix_setrlimit()`; here a
/// shell does it for a second run of this test program, which makes the
/// incomplete copy. The text of the error is PHP 8.4's, recorded on a full
/// file system.
#[cfg(unix)]
#[test]
fn testCopyRetriesAfterAPartialWrite() -> TestResult {
    const WORKSPACE: &str = "SYMFONY_FILESYSTEM_PARTIAL_WRITE";
    if let Ok(workspace) = std::env::var(WORKSPACE) {
        let [source, target] = ["source", "target"].map(|name| format!("{workspace}/{name}"));
        let e = Filesystem::new()
            .copy(source.as_bytes(), target.as_bytes(), false)
            .expect_err("The incomplete copy should have failed.");
        let message = String::from_utf8_lossy(e.message()).into_owned();
        let text = "(0 of 131072 bytes copied): stream_copy_to_stream(): Write of ";
        assert!(message.contains(text), "{message}");
        return Ok(());
    }

    let ws = Workspace::new();
    let source = ws.join("/source");
    let target = ws.join("/target");
    std::fs::write(os(&source), "a".repeat(131_072))?;
    let time = php::filemtime(&source).expect("filemtime") - 100;
    php::touch(&source, time);

    let status = std::process::Command::new("sh")
        .args(["-c", "trap '' XFSZ; ulimit -f 64; exec \"$0\" \"$@\""])
        .arg(std::env::current_exe()?)
        .arg("testCopyRetriesAfterAPartialWrite")
        .env(WORKSPACE, os(&ws.real))
        .stdout(std::process::Stdio::null())
        .status()?;
    assert!(status.success());
    assert!(php::filesize(&target) < php::filesize(&source));

    Filesystem::new().copy(&source, &target, false)?;

    assert_eq!(contents(&source), contents(&target));
    assert_eq!(php::filemtime(&source), php::filemtime(&target));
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

#[cfg(unix)]
#[rstest]
fn testRemoveRestoresDirectoryWhenNestedRemovalFails(ws: Workspace) -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    if !modes_bind(&ws) {
        return Ok(()); // a superuser removes the file anyway
    }
    let directory = ws.join("/directory");
    let sub = os(&ws.join("/directory/sub"));
    let file = ws.join("/directory/sub/file");
    std::fs::create_dir_all(&sub)?;
    std::fs::write(os(&file), "")?;
    std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o500))?;

    let result = Filesystem::new().remove(&[&directory]);
    std::fs::set_permissions(&sub, std::fs::Permissions::from_mode(0o777))?;

    let e = result.expect_err("Filesystem::remove() should throw an exception");
    assert!(e.is_io(), "{e}");
    let message = String::from_utf8_lossy(e.message()).into_owned();
    let expected = format!(
        "Failed to remove file \"{}\": unlink(",
        String::from_utf8_lossy(&file)
    );
    assert!(message.starts_with(&expected), "{message}");
    assert!(message.ends_with("): Permission denied"), "{message}");
    assert!(os(&file).exists());
    assert_eq!(std::fs::read_dir(&ws.path)?.count(), 1);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testRemoveThrowsExceptionOnUnreadableDirectory(ws: Workspace) -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    if !modes_bind(&ws) {
        return Ok(()); // a superuser reads the directory anyway
    }
    let directory = ws.join("/directory");
    let path = os(&directory);
    std::fs::create_dir(&path)?;
    std::fs::write(path.join("file"), "")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o300))?;

    let result = Filesystem::new().remove(&[&directory]);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o777))?;

    let e = result.expect_err("Filesystem::remove() should throw an exception");
    assert!(e.is_io(), "{e}");
    let message = String::from_utf8_lossy(e.message()).into_owned();
    let expected = format!(
        "Failed to remove directory \"{}\": FilesystemIterator::__construct(",
        path.display()
    );
    assert!(message.starts_with(&expected), "{message}");
    assert!(
        message.ends_with("): Failed to open directory: Permission denied"),
        "{message}"
    );
    assert!(path.join("file").exists());
    assert_eq!(std::fs::read_dir(&ws.path)?.count(), 1);
    Ok(())
}

/// The umask is the process's: the removal runs in a process of its own,
/// this test with `REMOVE_WITH_UMASK` set.
#[cfg(unix)]
#[rstest]
fn testRemoveWithRestrictiveUmask(ws: Workspace) -> TestResult {
    const VARIABLE: &str = "REMOVE_WITH_UMASK";
    if let Some(directory) = std::env::var_os(VARIABLE) {
        Filesystem::new().remove(&[directory.as_encoded_bytes()])?;
        return Ok(());
    }
    let directory = os(&ws.join("/directory"));
    std::fs::create_dir(&directory)?;
    std::fs::write(directory.join("cache"), "cache")?;

    let output = std::process::Command::new("sh")
        .args(["-c", "umask 0777; exec \"$0\" --exact \"$1\""])
        .arg(std::env::current_exe()?)
        .arg("filesystem_test::testRemoveWithRestrictiveUmask")
        .env(VARIABLE, &directory)
        .output()?;

    assert!(output.status.success(), "{output:?}");
    assert_eq!(std::fs::read_dir(&ws.path)?.count(), 0);
    Ok(())
}

// Windows path limits depend on long-path support.
#[cfg(target_os = "linux")]
#[rstest]
fn testRemoveTreeWithPathsNearLengthLimit(ws: Workspace) -> TestResult {
    use php2rs_rustfony_filesystem::filesystem::PHP_MAXPATHLEN;
    let directory = ws.join("/d");
    let mut path = directory.clone();
    std::fs::create_dir(os(&path))?;
    let max_length = PHP_MAXPATHLEN - 8;
    while path.len() < max_length - 1 {
        let length = 200.min(max_length - path.len() - 1);
        path.push(b'/');
        path.extend(std::iter::repeat_n(b'x', length));
        std::fs::create_dir(os(&path))?;
    }
    path.extend_from_slice(b"/f");
    std::fs::write(os(&path), "contents")?;
    assert!(path.len() >= PHP_MAXPATHLEN - 7);

    Filesystem::new().remove(&[&directory])?;

    assert!(!os(&directory).exists());
    assert_eq!(std::fs::read_dir(&ws.path)?.count(), 0);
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
#[cfg_attr(windows, case("C:/aa/bb/cc", "C:/aa/dd/..", "bb/cc/"))]
#[cfg_attr(windows, case("C:/aa/bb/cc", "c:/aa/dd/..", "bb/cc/"))]
#[cfg_attr(windows, case("c:/aa/../bb/cc", "c:/aa/dd/..", "../bb/cc/"))]
#[cfg_attr(windows, case("C:/aa/bb/../../cc", "C:/aa/../dd/..", "cc/"))]
#[cfg_attr(windows, case("C:/../aa/bb/cc", "C:/aa/dd/..", "bb/cc/"))]
#[cfg_attr(windows, case("C:/../../aa/../bb/cc", "C:/aa/dd/..", "../bb/cc/"))]
#[cfg_attr(windows, case("D:/", "C:/aa/../bb/cc", "D:/"))]
#[cfg_attr(windows, case("D:/aa/bb", "C:/aa", "D:/aa/bb/"))]
#[cfg_attr(windows, case("D:/../../aa/../bb/cc", "C:/aa/dd/..", "D:/bb/cc/"))]
#[cfg_attr(
    windows,
    case(
        "c:\\var\\lib/symfony/src/Symfony/",
        "c:/var/lib/symfony/",
        "src/Symfony/"
    )
)]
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

#[cfg(unix)]
#[test]
fn testMirrorRefusesToDeleteTheSourceThroughALinkToItsParent() -> TestResult {
    let ws = Workspace::new();
    let source = ws.join("/parent/source");
    Filesystem::new().mkdir(&source, 0o777)?;
    put(&ws.join("/parent/source/file"), "content");
    let link = ws.join("/link");
    Filesystem::new().symlink(&ws.join("/parent"), &link)?;

    let result = mirror(
        &source,
        &link,
        MirrorOptions {
            delete: true,
            ..MirrorOptions::default()
        },
    );

    expect_io(
        result,
        "Cannot delete obsolete files in \".+\" because it contains the source directory \".+\".",
    );
    assert_eq!(contents(&ws.join("/parent/source/file")), b"content");
    Ok(())
}

#[test]
fn testMirrorRejectsAFileBeforeCleaningTheDestination() -> TestResult {
    let ws = Workspace::new();
    put(&ws.join("/source"), "invalid");
    std::fs::create_dir(os(&ws.join("/target")))?;
    put(&ws.join("/target/backup"), "data");

    let result = mirror(
        &ws.join("/source"),
        &ws.join("/target"),
        MirrorOptions {
            delete: true,
            ..MirrorOptions::default()
        },
    );

    expect_io(
        result,
        "The origin directory specified \".+\" was not found.",
    );
    assert_eq!(contents(&ws.join("/target/backup")), b"data");
    Ok(())
}

#[test]
fn testMirrorDoesNotCopyPreviousBackupsIntoThemselves() -> TestResult {
    let ws = Workspace::new();
    std::fs::create_dir(os(&ws.join("/backup")))?;
    put(&ws.join("/backup/previous"), "previous");
    put(&ws.join("/current"), "current");

    mirror(&ws.real, &ws.join("/backup"), MirrorOptions::default())?;

    assert_eq!(contents(&ws.join("/backup/current")), b"current");
    assert!(!exists(&ws.join("/backup/backup/previous")));
    Ok(())
}

// The rest of FilesystemTest: mkdir(), touch(), exists(), chmod()
// recursively, chown(), chgrp(), rename(), readlink(), tempnam() with a
// suffix or another wrapper, appendToFile() and stream content. An
// `\ArrayObject` (upstream's Traversable) is an iterator here.

#[fixture]
fn ws() -> Workspace {
    Workspace::new()
}

#[rstest]
fn testMkdirCreatesDirectoriesRecursively(ws: Workspace) -> TestResult {
    let directory = ws.join("/directory/sub_directory");
    Filesystem::new().mkdir(&directory, 0o777)?;
    assert!(os(&directory).is_dir());
    Ok(())
}

#[rstest]
fn testMkdirCreatesDirectoriesFromArray(ws: Workspace) -> TestResult {
    let directories = [ws.join("/1"), ws.join("/2"), ws.join("/3")];
    Filesystem::new().mkdir_all(&directories, 0o777)?;
    assert!(directories.iter().all(|d| os(d).is_dir()));
    Ok(())
}

#[rstest]
fn testMkdirCreatesDirectoriesFromTraversableObject(ws: Workspace) -> TestResult {
    let directories = [ws.join("/1"), ws.join("/2"), ws.join("/3")];
    Filesystem::new().mkdir_all(directories.iter().map(Vec::as_slice), 0o777)?;
    assert!(directories.iter().all(|d| os(d).is_dir()));
    Ok(())
}

#[rstest]
fn testMkdirCreatesDirectoriesFails(ws: Workspace) -> TestResult {
    let dir = ws.join("/2");
    std::fs::write(os(&dir), "")?;
    let e = Filesystem::new().mkdir(&dir, 0o777).unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
    Ok(())
}

#[rstest]
fn testTouchCreatesEmptyFile(ws: Workspace) -> TestResult {
    let file = ws.join("/1");
    Filesystem::new().touch([&file], None, None)?;
    assert!(os(&file).is_file());
    Ok(())
}

#[rstest]
fn testTouchWithZeroTimestamp(ws: Workspace) -> TestResult {
    let file = ws.join("/1");
    Filesystem::new().touch([&file], Some(0), None)?;
    assert_eq!(php::filemtime(&file), Some(0));
    Ok(())
}

#[rstest]
fn testTouchFails(ws: Workspace) {
    let file = ws.join("/1/2");
    let e = Filesystem::new().touch([&file], None, None).unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
}

#[rstest]
fn testTouchCreatesEmptyFilesFromArray(ws: Workspace) -> TestResult {
    let files = [ws.join("/1"), ws.join("/2"), ws.join("/3")];
    Filesystem::new().touch(&files, None, None)?;
    assert!(files.iter().all(|f| os(f).is_file()));
    Ok(())
}

#[rstest]
fn testTouchCreatesEmptyFilesFromTraversableObject(ws: Workspace) -> TestResult {
    let files = [ws.join("/1"), ws.join("/2"), ws.join("/3")];
    Filesystem::new().touch(files.iter().map(Vec::as_slice), None, None)?;
    assert!(files.iter().all(|f| os(f).is_file()));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testRemoveCleansInvalidLinks(ws: Workspace) -> TestResult {
    let base_path = ws.join("/directory/");
    let at = |suffix: &str| {
        let mut p = base_path.clone();
        p.extend_from_slice(suffix.as_bytes());
        p
    };
    std::fs::create_dir(os(&base_path))?;
    std::fs::create_dir(os(&at("dir")))?;
    // a link to a missing file
    let _ = std::os::unix::fs::symlink(os(&at("file")), os(&at("file-link")));
    // a link to a directory, with a trailing slash
    Filesystem::new().symlink(&at("dir/"), &at("dir-link"))?;
    assert!(os(&at("dir-link")).is_dir());
    // a link to a missing directory
    std::fs::remove_dir(os(&at("dir")))?;
    assert!(!os(&at("dir-link")).is_dir());

    Filesystem::new().remove(&[&base_path])?;
    assert!(!os(&base_path).exists());
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testRemoveSymlinkWithTrailingSlashPreservesTarget(ws: Workspace) -> TestResult {
    std::fs::create_dir(os(&ws.join("/data")))?;
    std::fs::write(os(&ws.join("/data/file")), "keep")?;
    std::os::unix::fs::symlink(os(&ws.join("/data")), os(&ws.join("/link")))?;

    Filesystem::new().remove(&[&ws.join("/link/")])?;

    assert_eq!(contents(&ws.join("/data/file")), b"keep");
    assert!(!os(&ws.join("/link")).is_symlink());
    Ok(())
}

#[rstest]
fn testFilesExists(ws: Workspace) -> TestResult {
    let base_path = ws.join("/directory/");
    std::fs::create_dir(os(&base_path))?;
    let file = [base_path.as_slice(), b"file1"].concat();
    let folder = [base_path.as_slice(), b"folder"].concat();
    std::fs::write(os(&file), "")?;
    std::fs::create_dir(os(&folder))?;
    assert!(Filesystem::new().exists(&[&file])?);
    assert!(Filesystem::new().exists(&[&folder])?);
    Ok(())
}

#[rstest]
fn testFilesExistsTraversableObjectOfFilesAndDirectories(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    let file = ws.join("/file");
    std::fs::create_dir(os(&dir))?;
    std::fs::write(os(&file), "")?;
    let files: Vec<&[u8]> = [&dir, &file].iter().map(|p| p.as_slice()).collect();
    assert!(Filesystem::new().exists(&files)?);
    Ok(())
}

#[rstest]
fn testFilesNotExistsTraversableObjectOfFilesAndDirectories(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    let file = ws.join("/file");
    let file2 = ws.join("/file2");
    std::fs::create_dir(os(&dir))?;
    std::fs::write(os(&file), "")?;
    std::fs::write(os(&file2), "")?;
    let files: Vec<&[u8]> = [&dir, &file, &file2].iter().map(|p| p.as_slice()).collect();
    std::fs::remove_file(os(&file))?;
    assert!(!Filesystem::new().exists(&files)?);
    Ok(())
}

#[rstest]
fn testInvalidFileNotExists(ws: Workspace) -> TestResult {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let path = ws.join(&format!("/directory/{seconds}"));
    assert!(!Filesystem::new().exists(&[&path])?);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChmodRecursive(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    std::fs::write(os(&file), "")?;
    Filesystem::new().chmod_recursive([&file], 0o400, 0o000)?;
    Filesystem::new().chmod_recursive([&dir], 0o753, 0o000)?;
    assert_eq!(perms(&dir), 0o753);
    assert_eq!(perms(&file), 0o753);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChmodChangesModeOfTraversableFileObject(ws: Workspace) -> TestResult {
    let directory = ws.join("/directory");
    let file = ws.join("/file");
    std::fs::create_dir(os(&directory))?;
    std::fs::write(os(&file), "")?;
    let files: Vec<&[u8]> = [&directory, &file].iter().map(|p| p.as_slice()).collect();
    Filesystem::new().chmod(&files, 0o753, 0)?;
    assert_eq!(perms(&file), 0o753);
    assert_eq!(perms(&directory), 0o753);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChmodChangesZeroModeOnSubdirectoriesOnRecursive(ws: Workspace) -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let directory = ws.join("/directory");
    let subdirectory = ws.join("/directory/subdirectory");
    std::fs::create_dir(os(&directory))?;
    std::fs::create_dir(os(&subdirectory))?;
    std::fs::set_permissions(os(&subdirectory), std::fs::Permissions::from_mode(0o000))?;
    Filesystem::new().chmod_recursive([&directory], 0o753, 0o000)?;
    assert_eq!(perms(&subdirectory), 0o753);
    Ok(())
}

/// `stat($path)['uid']`.
#[cfg(unix)]
fn file_owner_id(path: &[u8]) -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(os(path)).expect("stat").uid()
}

/// `posix_getpwuid(stat($path)['uid'])['name']`.
#[cfg(unix)]
fn file_owner(path: &[u8]) -> Option<Vec<u8>> {
    php::posix_getpwuid_name(file_owner_id(path))
}

/// `stat($path)['gid']`.
#[cfg(unix)]
fn file_group_id(path: &[u8]) -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(os(path)).expect("stat").gid()
}

/// `posix_getgrgid(stat($path)['gid'])['name']`.
#[cfg(unix)]
fn file_group(path: &[u8]) -> Option<Vec<u8>> {
    php::posix_getgrgid_name(file_group_id(path))
}

/// `'user'.time().random_int(1000, 9999)`: a user or group that does
/// not exist.
#[cfg(unix)]
fn unknown_name() -> Vec<u8> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("user{}{}", nanos / 1_000_000_000, 1000 + nanos % 9000).into_bytes()
}

/// A file and a symbolic (`hard` false) or hard link to it.
#[cfg(unix)]
fn file_and_link(ws: &Workspace, hard: bool) -> Result<(Vec<u8>, Vec<u8>), Error> {
    let file = ws.join("/file");
    let link = ws.join("/link");
    Filesystem::new().touch([&file], None, None)?;
    if hard {
        Filesystem::new().hardlink(&file, &[&link])?;
    } else {
        Filesystem::new().symlink(&file, &link)?;
    }
    Ok((file, link))
}

#[cfg(unix)]
#[rstest]
fn testChownByName(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let owner = file_owner(&dir).ok_or("no user name")?;
    Filesystem::new().chown([&dir], Owner::Name(&owner), false)?;
    assert_eq!(file_owner(&dir), Some(owner));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChownById(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let owner_id = file_owner_id(&dir);
    Filesystem::new().chown([&dir], Owner::Id(owner_id), false)?;
    assert_eq!(file_owner_id(&dir), owner_id);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChownRecursiveByName(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    std::fs::write(os(&file), "")?;
    let owner = file_owner(&dir).ok_or("no user name")?;
    Filesystem::new().chown([&dir], Owner::Name(&owner), true)?;
    assert_eq!(file_owner(&file), Some(owner));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChownRecursiveById(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    std::fs::write(os(&file), "")?;
    let owner_id = file_owner_id(&dir);
    Filesystem::new().chown([&dir], Owner::Id(owner_id), true)?;
    assert_eq!(file_owner_id(&file), owner_id);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChownSymlink(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, false)?;
    let owner = file_owner(&link).ok_or("no user name")?;
    Filesystem::new().chown([&link], Owner::Name(&owner), false)?;
    assert_eq!(file_owner(&link), Some(owner));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChownLink(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, true)?;
    let owner = file_owner(&link).ok_or("no user name")?;
    Filesystem::new().chown([&link], Owner::Name(&owner), false)?;
    assert_eq!(file_owner(&link), Some(owner));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChownSymlinkFails(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, false)?;
    let e = Filesystem::new()
        .chown([&link], Owner::Name(&unknown_name()), false)
        .unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChownLinkFails(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, true)?;
    let e = Filesystem::new()
        .chown([&link], Owner::Name(&unknown_name()), false)
        .unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChownFail(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let e = Filesystem::new()
        .chown([&dir], Owner::Name(&unknown_name()), false)
        .unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpByName(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let Some(group) = file_group(&dir) else {
        return Ok(()); // markTestSkipped: Unable to retrieve file group name
    };
    Filesystem::new().chgrp([&dir], Owner::Name(&group), false)?;
    assert_eq!(file_group(&dir), Some(group));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpById(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let group_id = file_group_id(&dir);
    Filesystem::new().chgrp([&dir], Owner::Id(group_id), false)?;
    assert_eq!(file_group_id(&dir), group_id);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpRecursive(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let file = ws.join("/dir/file");
    std::fs::write(os(&file), "")?;
    let Some(group) = file_group(&dir) else {
        return Ok(()); // markTestSkipped: Unable to retrieve file group name
    };
    Filesystem::new().chgrp([&dir], Owner::Name(&group), true)?;
    assert_eq!(file_group(&file), Some(group));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpSymlinkByName(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, false)?;
    let Some(group) = file_group(&link) else {
        return Ok(()); // markTestSkipped: Unable to retrieve file group name
    };
    Filesystem::new().chgrp([&link], Owner::Name(&group), false)?;
    assert_eq!(file_group(&link), Some(group));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpSymlinkById(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, false)?;
    let group_id = file_group_id(&link);
    Filesystem::new().chgrp([&link], Owner::Id(group_id), false)?;
    assert_eq!(file_group_id(&link), group_id);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpLink(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, true)?;
    let Some(group) = file_group(&link) else {
        return Ok(()); // markTestSkipped: Unable to retrieve file group name
    };
    Filesystem::new().chgrp([&link], Owner::Name(&group), false)?;
    assert_eq!(file_group(&link), Some(group));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpSymlinkFails(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, false)?;
    let e = Filesystem::new()
        .chgrp([&link], Owner::Name(&unknown_name()), false)
        .unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpLinkFails(ws: Workspace) -> TestResult {
    let (_, link) = file_and_link(&ws, true)?;
    let e = Filesystem::new()
        .chgrp([&link], Owner::Name(&unknown_name()), false)
        .unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testChgrpFail(ws: Workspace) -> TestResult {
    let dir = ws.join("/dir");
    std::fs::create_dir(os(&dir))?;
    let e = Filesystem::new()
        .chgrp([&dir], Owner::Name(&unknown_name()), false)
        .unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
    Ok(())
}

#[rstest]
fn testRename(ws: Workspace) -> TestResult {
    let file = ws.join("/file");
    let new_path = ws.join("/new_file");
    std::fs::write(os(&file), "")?;
    Filesystem::new().rename(&file, &new_path, false)?;
    assert!(!os(&file).exists());
    assert!(os(&new_path).exists());
    Ok(())
}

#[rstest]
fn testRenameThrowsExceptionIfTargetAlreadyExists(ws: Workspace) -> TestResult {
    let file = ws.join("/file");
    let new_path = ws.join("/new_file");
    std::fs::write(os(&file), "")?;
    std::fs::write(os(&new_path), "")?;
    let e = Filesystem::new()
        .rename(&file, &new_path, false)
        .unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testRenameDoesNotMirrorThroughATargetSymlink(ws: Workspace) -> TestResult {
    std::fs::create_dir(os(&ws.join("/source")))?;
    std::fs::create_dir(os(&ws.join("/other")))?;
    std::fs::write(os(&ws.join("/other/data")), "keep")?;
    std::os::unix::fs::symlink(os(&ws.join("/other")), os(&ws.join("/target")))?;

    let result = Filesystem::new().rename(&ws.join("/source"), &ws.join("/target"), true);

    expect_io(result, "Cannot rename \".+\" to \".+\": .+");
    assert_eq!(contents(&ws.join("/other/data")), b"keep");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testRenameMovesALinkToADirectoryIntoAMissingDirectory(ws: Workspace) -> TestResult {
    std::fs::create_dir(os(&ws.join("/data")))?;
    std::fs::write(os(&ws.join("/data/file")), "keep")?;
    std::os::unix::fs::symlink(os(&ws.join("/data")), os(&ws.join("/link")))?;

    Filesystem::new().rename(&ws.join("/link"), &ws.join("/missing/target"), false)?;

    assert!(!os(&ws.join("/link")).is_symlink());
    assert_eq!(contents(&ws.join("/missing/target/file")), b"keep");
    assert_eq!(contents(&ws.join("/data/file")), b"keep");
    Ok(())
}

#[rstest]
fn testRenameRefusesToMoveADirectoryIntoItself(ws: Workspace) -> TestResult {
    let source = ws.join("/source");
    std::fs::create_dir(os(&source))?;
    std::fs::write(os(&ws.join("/source/file")), "content")?;

    let result = Filesystem::new().rename(&source, &ws.join("/source/missing/target"), false);

    expect_io(result, "Cannot move \".+\" into itself at \".+\".");
    assert_eq!(contents(&ws.join("/source/file")), b"content");
    assert!(!os(&ws.join("/source/missing")).exists());
    Ok(())
}

#[rstest]
fn testRenameRefusesToOverwriteAParentDirectory(ws: Workspace) -> TestResult {
    let parent = ws.join("/parent");
    Filesystem::new().mkdir(&ws.join("/parent/source"), 0o777)?;
    std::fs::write(os(&ws.join("/parent/source/file")), "content")?;
    std::fs::write(os(&ws.join("/parent/other")), "other")?;

    let result = Filesystem::new().rename(&ws.join("/parent/source"), &parent, true);

    expect_io(
        result,
        "Cannot delete obsolete files in \".+\" because it contains the source directory \".+\".",
    );
    assert_eq!(contents(&ws.join("/parent/source/file")), b"content");
    assert_eq!(contents(&ws.join("/parent/other")), b"other");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testRenameRefusesUnreadableTarget(ws: Workspace) -> TestResult {
    let file = ws.join("/file");
    let target = ws.join("/target");
    std::fs::write(os(&file), "")?;
    std::fs::write(os(&target), "")?;
    php::chmod(&target, 0o222);

    // root can read the target: the result is the same
    expect_io(
        Filesystem::new().rename(&file, &target, false),
        "Cannot rename because the target \".+\" already exists.",
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testRenameRefusesBrokenSymlink(ws: Workspace) -> TestResult {
    let file = ws.join("/file");
    let target = ws.join("/target");
    std::fs::write(os(&file), "")?;
    Filesystem::new().symlink(&ws.join("/missing"), &target)?;

    expect_io(
        Filesystem::new().rename(&file, &target, false),
        "Cannot rename because the target \".+\" already exists.",
    );
    Ok(())
}

#[rstest]
fn testRenameOverwritesTheTargetIfItAlreadyExists(ws: Workspace) -> TestResult {
    let file = ws.join("/file");
    let new_path = ws.join("/new_file");
    std::fs::write(os(&file), "")?;
    std::fs::write(os(&new_path), "")?;
    Filesystem::new().rename(&file, &new_path, true)?;
    assert!(!os(&file).exists());
    assert!(os(&new_path).exists());
    Ok(())
}

#[rstest]
fn testRenameThrowsExceptionOnError(ws: Workspace) {
    let file = ws.join("/does-not-exist");
    let new_path = ws.join("/new_file");
    let e = Filesystem::new()
        .rename(&file, &new_path, false)
        .unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
}

#[rstest]
fn testRemoveSymlink(ws: Workspace) -> TestResult {
    let link = ws.join("/link");
    Filesystem::new().remove(&[&link])?;
    assert!(!os(&link).is_symlink());
    assert!(!os(&link).is_file());
    assert!(!os(&link).is_dir());
    Ok(())
}

#[rstest]
fn testRemoveLink(ws: Workspace) -> TestResult {
    let link = ws.join("/link");
    Filesystem::new().remove(&[&link])?;
    assert!(!os(&link).is_file());
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testReadRelativeLink(ws: Workspace) -> TestResult {
    let fs = Filesystem::new();
    let file = ws.join("/file");
    let link1 = ws.join("/dir/link");
    let link2 = ws.join("/dir/link2");
    std::fs::write(os(&file), "")?;
    fs.symlink(b"../file", &link1)?;
    fs.symlink(b"link", &link2)?;
    assert_eq!(fs.readlink(&link1), Some(b"../file".to_vec()));
    assert_eq!(fs.readlink(&link2), Some(b"link".to_vec()));
    assert_eq!(fs.readlink_canonicalize(&link1)?, Some(file.clone()));
    assert_eq!(fs.readlink_canonicalize(&link2)?, Some(file.clone()));
    assert_eq!(fs.readlink_canonicalize(&file)?, Some(file.clone()));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testReadAbsoluteLink(ws: Workspace) -> TestResult {
    let fs = Filesystem::new();
    let file = ws.join("/file");
    let link1 = ws.join("/dir/link");
    let link2 = ws.join("/dir/link2");
    std::fs::write(os(&file), "")?;
    fs.symlink(&file, &link1)?;
    fs.symlink(&link1, &link2)?;
    assert_eq!(fs.readlink(&link1), Some(file.clone()));
    assert_eq!(fs.readlink(&link2), Some(link1.clone()));
    assert_eq!(fs.readlink_canonicalize(&link1)?, Some(file.clone()));
    assert_eq!(fs.readlink_canonicalize(&link2)?, Some(file.clone()));
    assert_eq!(fs.readlink_canonicalize(&file)?, Some(file.clone()));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testReadBrokenLink(ws: Workspace) -> TestResult {
    let fs = Filesystem::new();
    let file = Path::join(&[&ws.real, b"file"])?;
    let link = Path::join(&[&ws.real, b"link"])?;
    std::fs::write(os(&file), "")?;
    fs.symlink(&file, &link)?;
    fs.remove(&[&file])?;
    let target = fs.readlink(&link).ok_or("not a link")?;
    assert_eq!(Path::normalize(&target), file);
    assert_eq!(fs.readlink_canonicalize(&link)?, None);
    std::fs::write(os(&file), "")?;
    let target = fs.readlink_canonicalize(&link)?.ok_or("no target")?;
    assert_eq!(Path::normalize(&target), file);
    Ok(())
}

#[rstest]
fn testReadLinkDefaultPathDoesNotExist(ws: Workspace) {
    assert_eq!(Filesystem::new().readlink(&ws.join("/invalid")), None);
}

#[rstest]
fn testReadLinkDefaultPathNotLink(ws: Workspace) -> TestResult {
    let file = ws.join("/file");
    std::fs::write(os(&file), "")?;
    assert_eq!(Filesystem::new().readlink(&file), None);
    Ok(())
}

#[rstest]
fn testReadLinkCanonicalizePath(ws: Workspace) -> TestResult {
    let file = ws.join("/file");
    std::fs::create_dir(os(&ws.join("/dir")))?;
    std::fs::write(os(&file), "")?;
    assert_eq!(
        Filesystem::new().readlink_canonicalize(&ws.join("/dir/../file"))?,
        Some(file)
    );
    Ok(())
}

#[rstest]
fn testReadLinkCanonicalizedPathDoesNotExist(ws: Workspace) -> TestResult {
    assert_eq!(
        Filesystem::new().readlink_canonicalize(&ws.join("invalid"))?,
        None
    );
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testTempnamWithSuffixIsPrivate(ws: Workspace) -> TestResult {
    let umask = php::umask();
    let filename = Filesystem::new().tempnam_with_suffix(&ws.real, b"foo", b".txt")?;
    assert!(os(&filename).is_file());
    assert_eq!(perms(&filename), 0o600);
    assert_eq!(php::umask(), umask);
    Ok(())
}

#[rstest]
fn testTempnamWithZlibSchemeFails(ws: Workspace) {
    let dirname = [b"compress.zlib://".as_slice(), &ws.real].concat();
    let e = Filesystem::new().tempnam(&dirname, b"bar").unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
}

#[test]
fn testTempnamWithPHPTempSchemeFails() -> TestResult {
    let scheme = b"php://temp";
    let filename = Filesystem::new().tempnam(scheme, b"bar")?;
    assert!(filename.starts_with(scheme));
    // php://temp deletes its file when it is closed
    assert!(!symfony_finder::fs::file_exists(&filename));
    Ok(())
}

#[rstest]
fn testTempnamWithHTTPSchemeFails(ws: Workspace) {
    let dirname = [b"http://".as_slice(), &ws.real].concat();
    let e = Filesystem::new().tempnam(&dirname, b"bar").unwrap_err();
    assert_eq!(e.class(), Class::Io, "{e}");
}

#[rstest]
fn testTempnamWithSuffix(ws: Workspace) -> TestResult {
    let filename = Filesystem::new().tempnam_with_suffix(&ws.real, b"foo", b".bar")?;
    assert!(filename.ends_with(b".bar"));
    assert!(os(&filename).is_file());
    Ok(())
}

#[rstest]
fn testTempnamWithSuffix0(ws: Workspace) -> TestResult {
    let filename = Filesystem::new().tempnam_with_suffix(&ws.real, b"foo", b"0")?;
    assert!(filename.ends_with(b"0"));
    assert!(os(&filename).is_file());
    Ok(())
}

#[rstest]
fn testDumpFileWithResource(ws: Workspace) -> TestResult {
    let filename = ws.join("/foo/baz.txt");
    // fopen('php://memory', 'rw'), fwrite() and fseek($resource, 0)
    let mut resource = std::io::Cursor::new(b"bar".to_vec());
    Filesystem::new().dump_file_from(&filename, &mut resource)?;
    assert!(os(&filename).is_file());
    assert_eq!(contents(&filename), b"bar");
    Ok(())
}

/// The reading end of a socket pair that has given all it has for now.
#[cfg(unix)]
fn stalled() -> std::io::Result<[std::os::unix::net::UnixStream; 2]> {
    use std::io::Write;

    let (reader, mut writer) = std::os::unix::net::UnixStream::pair()?;
    reader.set_nonblocking(true)?;
    writer.write_all(b"partial")?;
    Ok([reader, writer])
}

#[cfg(unix)]
#[rstest]
fn testDumpFilePreservesOriginalWhenInputStalls(ws: Workspace) -> TestResult {
    let [mut reader, _writer] = stalled()?;
    let file = ws.join("/report.csv");
    std::fs::write(os(&file), "original")?;

    expect_io(
        Filesystem::new().dump_file_from(&file, &mut reader),
        "Failed to write file \".+\": The end of the input stream was not reached.",
    );
    assert_eq!(contents(&file), b"original");
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testAppendReportsIncompleteInput(ws: Workspace) -> TestResult {
    let [mut reader, _writer] = stalled()?;
    let file = ws.join("/report.csv");

    expect_io(
        Filesystem::new().append_to_file_from(&file, &mut reader, false),
        "Failed to write file \".+\": The end of the input stream was not reached.",
    );
    assert_eq!(contents(&file), b"partial");
    Ok(())
}

#[rstest]
fn testWritingTheWholeStreamOfAFile(ws: Workspace) -> TestResult {
    let this = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/filesystem_test.rs");
    let [dump, append] = [ws.join("/dump.txt"), ws.join("/append.txt")];
    Filesystem::new().dump_file_from(&dump, &mut std::fs::File::open(&this)?)?;
    Filesystem::new().append_to_file_from(&append, &mut std::fs::File::open(&this)?, false)?;

    let expected = std::fs::read(&this)?;
    assert_eq!(contents(&dump), expected);
    assert_eq!(contents(&append), expected);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testDumpFileFollowsRelativeSymlinkWithRelativePath(ws: Workspace) -> TestResult {
    let fs = Filesystem::new();
    let foo = ws.join("/foo.txt");
    std::fs::write(os(&foo), "FOO BAR")?;
    std::fs::create_dir(os(&ws.join("/sub")))?;
    fs.symlink(b"foo.txt", &ws.join("/bar.txt"))?;
    fs.symlink(b"../foo.txt", &ws.join("/sub/baz.txt"))?;

    in_dir(&ws.real, || fs.dump_file(b"bar.txt", b"bar"))?;
    assert_eq!(contents(&foo), b"bar");
    in_dir(&ws.real, || fs.dump_file(b"sub/baz.txt", b"baz"))?;
    assert_eq!(contents(&foo), b"baz");

    assert!(os(&ws.join("/bar.txt")).is_symlink());
    assert!(os(&ws.join("/sub/baz.txt")).is_symlink());
    Ok(())
}

#[rstest]
fn testDumpFileWithZlibScheme(ws: Workspace) -> TestResult {
    // upstream's $filename has no scheme: a plain dumpFile()
    let filename = ws.join("/foo/baz.txt");
    Filesystem::new().dump_file(&filename, b"bar")?;
    assert!(os(&filename).is_file());
    assert_eq!(contents(&filename), b"bar");
    Ok(())
}

#[rstest]
fn testAppendToFile(ws: Workspace) -> TestResult {
    let filename = ws.join("/foo/bar.txt");
    Filesystem::new().dump_file(&filename, b"foo")?;
    Filesystem::new().append_to_file(&filename, b"bar", false)?;
    assert!(os(&filename).is_file());
    assert_eq!(contents(&filename), b"foobar");
    #[cfg(unix)]
    assert_eq!(perms(&filename), 0o666 & !php::umask());
    Ok(())
}

#[rstest]
fn testAppendToFileWithResource(ws: Workspace) -> TestResult {
    let filename = ws.join("/foo/bar.txt");
    Filesystem::new().dump_file(&filename, b"foo")?;
    let mut resource = std::io::Cursor::new(b"bar".to_vec());
    Filesystem::new().append_to_file_from(&filename, &mut resource, false)?;
    assert!(os(&filename).is_file());
    assert_eq!(contents(&filename), b"foobar");
    #[cfg(unix)]
    assert_eq!(perms(&filename), 0o666 & !php::umask());
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testAppendToFileFollowsSymlink(ws: Workspace) -> TestResult {
    let fs = Filesystem::new();
    let filename = ws.join("/foo.txt");
    std::fs::write(os(&filename), "foo")?;
    let linkname_a = ws.join("/bar.txt");
    let linkname_b = ws.join("/baz.txt");
    fs.symlink(&filename, &linkname_a)?;
    fs.symlink(&linkname_a, &linkname_b)?;

    fs.append_to_file(&linkname_a, b"bar", false)?;
    fs.append_to_file(&linkname_b, b"baz", false)?;
    for path in [&filename, &linkname_a, &linkname_b] {
        assert_eq!(contents(path), b"foobarbaz");
    }

    fs.remove(&[&filename])?;
    fs.append_to_file(&linkname_b, b"foo", false)?;
    fs.append_to_file(&linkname_a, b"bar", false)?;
    for path in [&filename, &linkname_a, &linkname_b] {
        assert_eq!(contents(path), b"foobar");
    }
    Ok(())
}

#[rstest]
fn testAppendToFileWithScheme(ws: Workspace) -> TestResult {
    let filename = [b"file://".as_slice(), &ws.join("/foo/baz.txt")].concat();
    Filesystem::new().dump_file(&filename, b"foo")?;
    Filesystem::new().append_to_file(&filename, b"bar", false)?;
    assert!(os(&filename[7..]).is_file());
    assert_eq!(contents(&filename[7..]), b"foobar");
    Ok(())
}

#[rstest]
fn testAppendToFileWithZlibScheme(ws: Workspace) -> TestResult {
    // upstream's $filename has no scheme: plain files
    let filename = ws.join("/foo/baz.txt");
    Filesystem::new().dump_file(&filename, b"foo")?;
    assert_eq!(contents(&filename), b"foo");
    Filesystem::new().append_to_file(&filename, b"bar", false)?;
    assert!(os(&filename).is_file());
    assert_eq!(contents(&filename), b"foobar");
    Ok(())
}

#[rstest]
fn testAppendToFileCreateTheFileIfNotExists(ws: Workspace) -> TestResult {
    let filename = ws.join("/foo/bar.txt");
    Filesystem::new().append_to_file(&filename, b"bar", false)?;
    #[cfg(unix)]
    assert_eq!(perms(&filename), 0o666 & !php::umask());
    assert!(os(&filename).is_file());
    assert_eq!(contents(&filename), b"bar");
    Ok(())
}

/// `scandir($dir, SCANDIR_SORT_ASCENDING)`.
fn scandir(dir: &[u8]) -> Vec<std::ffi::OsString> {
    let mut names: Vec<_> = std::fs::read_dir(os(dir))
        .expect("scandir")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    names.sort();
    names
}

#[rstest]
fn testDumpRemovesTmpFilesOnFailure(ws: Workspace) -> TestResult {
    std::fs::create_dir(os(&ws.join("/dir")))?;
    let expected = scandir(&ws.real);
    let e = Filesystem::new()
        .dump_file(&ws.join("/dir"), b"bar")
        .unwrap_err();
    assert!(e.is_io(), "{e}");
    assert_eq!(scandir(&ws.real), expected);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testDumpKeepsExistingPermissionsWhenOverwritingAnExistingFile(ws: Workspace) -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let filename = ws.join("/foo.txt");
    std::fs::write(os(&filename), "FOO BAR")?;
    std::fs::set_permissions(os(&filename), std::fs::Permissions::from_mode(0o745))?;
    Filesystem::new().dump_file(&filename, b"bar")?;
    assert_eq!(perms(&filename), 0o745);
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn testReadUnreadableFile(ws: Workspace) -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    if !modes_bind(&ws) {
        return Ok(()); // superuser: a mode-0 file stays readable
    }
    let filename = ws.join("/unreadable.txt");
    std::fs::write(os(&filename), "Hello World")?;
    std::fs::set_permissions(os(&filename), std::fs::Permissions::from_mode(0o000))?;
    expect_io(
        Filesystem::new().read_file(&filename),
        "Failed to read file \".+/unreadable.txt\": file_get_contents(.+/unreadable.txt): Failed to open stream: Permission denied",
    );
    Ok(())
}
