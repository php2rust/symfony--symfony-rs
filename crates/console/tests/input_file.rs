//! Port of Symfony\Component\Console\Tests\Input\File\InputFileTest.php.
//!
//! `InputFile::cleanupAll()` (upstream's `tearDown()`) removes every
//! temporary input file of the process, so the tests that make one run
//! one at a time ([`TempDir`] holds a lock).
//!
//! Upstream: symfony/console Tests/Input/File/InputFileTest.php

#![expect(clippy::expect_used, reason = "a failed setup step is a test failure")]

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value as php_value;
use php2rs_rustfony_console::input::file::input_file::{INVALID_FILE_EXCEPTION_CLASS, InputFile};
use symfony_filesystem::php as fs;

static SERIAL: Mutex<()> = Mutex::new(());

/// `setUp()` and `tearDown()`: a new directory under the system's
/// temporary directory, removed afterwards with every temporary input
/// file.
pub struct TempDir {
    path: PathBuf,
    _serial: MutexGuard<'static, ()>,
}

impl TempDir {
    pub fn new() -> Self {
        let serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let mut random = [0u8; 8];
        getrandom::fill(&mut random).expect("random bytes");
        let name = u64::from_be_bytes(random);
        let path = Path::new(&String::from_utf8_lossy(&fs::sys_get_temp_dir()).into_owned())
            .join(format!("input_file_{name:016x}"));
        std::fs::create_dir_all(&path).expect("mkdir");
        Self {
            path,
            _serial: serial,
        }
    }

    /// `$this->tempDir.'/'.$name`, as PHP's string.
    pub fn file(&self, name: &str) -> String {
        format!("{}/{name}", self.path.display())
    }

    /// `file_put_contents($this->tempDir.'/'.$name, $data)`.
    pub fn put(&self, name: &str, data: &[u8]) -> String {
        let path = self.file(name);
        std::fs::write(&path, data).expect("file_put_contents");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
        InputFile::cleanup_all();
    }
}

fn realpath(path: &str) -> Option<Vec<u8>> {
    symfony_finder::fs::realpath(path.as_bytes())
}

fn exists(path: &[u8]) -> bool {
    symfony_finder::fs::file_exists(path)
}

/// `$this->expectException(InvalidFileException::class)` and
/// `$this->expectExceptionMessage($message)`.
fn assert_invalid_file<T: std::fmt::Debug>(
    result: php2rs_rustfony_console::exception::Result<T>,
    message: &str,
) {
    let error = result.expect_err("an InvalidFileException");
    assert_eq!(INVALID_FILE_EXCEPTION_CLASS, error.class());
    assert!(
        error.message().contains(message),
        "{:?} contains {message:?}",
        error.message()
    );
}

/// A 1x1 transparent PNG (upstream's base64 data).
fn png() -> Vec<u8> {
    php_value::base64::decode(
        b"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
    )
}

#[test]
fn testFromDataCreatesTemporaryFile() {
    let _dir = TempDir::new();
    let data = b"test content";
    let file = InputFile::from_data(data, None).expect("fromData");

    assert!(file.is_valid());
    assert!(file.is_temp_file());
    assert_eq!(data.to_vec(), file.get_contents().expect("contents"));
    let mut prefix = fs::sys_get_temp_dir();
    prefix.extend_from_slice(b"/symfony_input_");
    assert!(file.get_pathname().starts_with(&prefix));
}

#[test]
fn testFromDataWithFormat() {
    let _dir = TempDir::new();
    let file = InputFile::from_data(b"test content", Some("txt")).expect("fromData");

    assert!(file.get_pathname().ends_with(b".txt"));
}

#[test]
#[cfg(unix)]
fn testFromDataRestrictsTempFilePermissions() {
    let _dir = TempDir::new();
    let file = InputFile::from_data(b"sensitive", None).expect("fromData");

    assert_eq!(
        Some(0o600),
        fs::fileperms(file.get_pathname()).map(|mode| mode & 0o777)
    );
}

#[test]
#[cfg(unix)]
fn testFromDataRestoresUmaskOnSuccess() {
    let _dir = TempDir::new();
    let before = fs::umask();

    InputFile::from_data(b"payload", None).expect("fromData");

    assert_eq!(before, fs::umask());
}

#[test]
#[cfg(unix)]
fn testFromDataRestoresUmaskOnFailure() {
    let _dir = TempDir::new();
    let before = fs::umask();

    let result = InputFile::from_data(b"payload", Some("/does-not-exist/file"));
    assert_eq!(
        INVALID_FILE_EXCEPTION_CLASS,
        result.expect_err("an InvalidFileException").class()
    );

    assert_eq!(before, fs::umask());
}

#[test]
fn testFromPathWithExistingFile() {
    let dir = TempDir::new();
    let path = dir.put("test.txt", b"test content");

    let file = InputFile::from_path(path.as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert!(!file.is_temp_file());
    assert_eq!(
        b"test content".to_vec(),
        file.get_contents().expect("contents")
    );
}

#[test]
fn testFromPathWithNonExistentFile() {
    assert_invalid_file(
        InputFile::from_path(b"/non/existent/file.txt"),
        "does not exist",
    );
}

#[test]
fn testFromPathWithSpacesInName() {
    let dir = TempDir::new();
    let path = dir.put("my file with spaces.txt", b"test content");

    let file = InputFile::from_path(path.as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(
        b"test content".to_vec(),
        file.get_contents().expect("contents")
    );
}

#[test]
fn testFromPathWithDoubleQuotes() {
    let dir = TempDir::new();
    let path = dir.put("quoted file.txt", b"test content");

    let file = InputFile::from_path(format!("\"{path}\"").as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(realpath(&path), file.get_real_path());
}

#[test]
fn testFromPathWithSingleQuotes() {
    let dir = TempDir::new();
    let path = dir.put("quoted file.txt", b"test content");

    let file = InputFile::from_path(format!("'{path}'").as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(realpath(&path), file.get_real_path());
}

#[test]
#[cfg(unix)]
fn testFromPathWithEscapedSpaces() {
    let dir = TempDir::new();
    let path = dir.put("escaped file.txt", b"test content");

    let escaped_path = path.replace(' ', "\\ ");
    let file = InputFile::from_path(escaped_path.as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(realpath(&path), file.get_real_path());
}

#[test]
fn testFromPathWithFileUri() {
    let dir = TempDir::new();
    let path = dir.put("uri file.txt", b"test content");

    let file = InputFile::from_path(format!("file://{path}").as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(realpath(&path), file.get_real_path());
}

#[test]
fn testFromPathWithFileUriAndEncodedSpaces() {
    let dir = TempDir::new();
    let path = dir.put("uri encoded file.txt", b"test content");

    let encoded_path = format!("file://{}", path.replace(' ', "%20"));
    let file = InputFile::from_path(encoded_path.as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(realpath(&path), file.get_real_path());
}

#[test]
fn testGetMimeType() {
    let dir = TempDir::new();
    let path = dir.put("test.png", &png());

    let file = InputFile::from_path(path.as_bytes()).expect("fromPath");

    assert_eq!(Some("image/png".to_owned()), file.get_mime_type());
}

#[test]
fn testGuessExtension() {
    let dir = TempDir::new();
    let path = dir.put("test.png", &png());

    let file = InputFile::from_path(path.as_bytes()).expect("fromPath");

    assert_eq!(Some("png".to_owned()), file.guess_extension());
}

#[test]
fn testMoveTemporaryFile() {
    let dir = TempDir::new();
    let file = InputFile::from_data(b"test content", None).expect("fromData");
    let original_path = file.get_pathname().to_vec();

    let destination = dir.file("destination");
    std::fs::create_dir_all(&destination).expect("mkdir");

    let moved_file = file
        .r#move(destination.as_bytes(), Some(b"moved.txt"))
        .expect("move");

    assert!(!exists(&original_path));
    assert!(exists(format!("{destination}/moved.txt").as_bytes()));
    assert_eq!(
        b"test content".to_vec(),
        moved_file.get_contents().expect("contents")
    );
    assert!(!moved_file.is_temp_file());
}

#[test]
fn testMoveNonTemporaryFileCopies() {
    let dir = TempDir::new();
    let path = dir.put("original.txt", b"test content");

    let file = InputFile::from_path(path.as_bytes()).expect("fromPath");

    let destination = dir.file("destination");
    std::fs::create_dir_all(&destination).expect("mkdir");

    let moved_file = file
        .r#move(destination.as_bytes(), Some(b"copied.txt"))
        .expect("move");

    assert!(exists(path.as_bytes()));
    assert!(exists(format!("{destination}/copied.txt").as_bytes()));
    assert_eq!(
        b"test content".to_vec(),
        moved_file.get_contents().expect("contents")
    );
}

#[test]
fn testMoveCreatesDirectory() {
    let dir = TempDir::new();
    let file = InputFile::from_data(b"test content", None).expect("fromData");

    let destination = dir.file("new/nested/directory");
    file.r#move(destination.as_bytes(), Some(b"file.txt"))
        .expect("move");

    assert!(symfony_finder::fs::is_dir(destination.as_bytes()));
    assert!(exists(format!("{destination}/file.txt").as_bytes()));
}

#[test]
#[cfg(unix)]
fn testMoveToNonWritableDirectory() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = TempDir::new();
    let file = InputFile::from_data(b"test content", None).expect("fromData");

    let destination = dir.file("readonly");
    std::fs::create_dir_all(&destination).expect("mkdir");
    std::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o555)).expect("chmod");

    let result = file.r#move(destination.as_bytes(), Some(b"file.txt"));
    std::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o777)).expect("chmod");

    assert_eq!(
        INVALID_FILE_EXCEPTION_CLASS,
        result.expect_err("an InvalidFileException").class()
    );
}

#[test]
fn testCleanupRemovesTempFile() {
    let _dir = TempDir::new();
    let file = InputFile::from_data(b"test content", None).expect("fromData");
    let path = file.get_pathname().to_vec();

    assert!(exists(&path));

    file.cleanup();

    assert!(!exists(&path));
}

#[test]
fn testCleanupDoesNothingForNonTempFile() {
    let dir = TempDir::new();
    let path = dir.put("permanent.txt", b"test content");

    let file = InputFile::from_path(path.as_bytes()).expect("fromPath");
    file.cleanup();

    assert!(exists(path.as_bytes()));
}

#[test]
fn testIsValid() {
    let dir = TempDir::new();
    let path = dir.put("valid.txt", b"test");

    let file = InputFile::from_path(path.as_bytes()).expect("fromPath");
    assert!(file.is_valid());

    std::fs::remove_file(&path).expect("unlink");
    assert!(!file.is_valid());
}

#[test]
fn testGetHumanReadableSize() {
    let _dir = TempDir::new();
    let file = InputFile::from_data(&[b'x'; 1024], None).expect("fromData");
    assert_eq!(
        "1.0 KB",
        file.get_human_readable_size().expect("human readable size")
    );

    let file = InputFile::from_data(&[b'x'; 100], None).expect("fromData");
    assert_eq!(
        "100.0 B",
        file.get_human_readable_size().expect("human readable size")
    );
}

#[test]
fn testGetContentsThrowsForInvalidFile() {
    let dir = TempDir::new();
    let path = dir.put("to_delete.txt", b"test");

    let file = InputFile::from_path(path.as_bytes()).expect("fromPath");
    std::fs::remove_file(&path).expect("unlink");

    assert_invalid_file(file.get_contents(), "Cannot read an invalid file");
}

#[test]
fn testFromPathWithFileUriPreservesPlusSigns() {
    let dir = TempDir::new();
    let path = dir.put("a+b.txt", b"test content");

    let uri = format!("file://{}", path.replace('\\', "/"));
    let file = InputFile::from_path(uri.as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(realpath(&path), file.get_real_path());
}

#[test]
fn testFromPathWithLocalhostFileUri() {
    let dir = TempDir::new();
    let path = dir.put("localhost file.txt", b"test content");

    let slashes = path.replace('\\', "/");
    let uri = format!("file://LOCALHOST/{}", slashes.trim_start_matches('/'));
    let file = InputFile::from_path(uri.as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(realpath(&path), file.get_real_path());
}

#[test]
fn testFromPathWithUppercaseFileUriScheme() {
    let dir = TempDir::new();
    let path = dir.put("uppercase.txt", b"test content");

    let uri = format!("FILE://{}", path.replace('\\', "/"));
    let file = InputFile::from_path(uri.as_bytes()).expect("fromPath");

    assert!(file.is_valid());
    assert_eq!(realpath(&path), file.get_real_path());
}

/// Backslashes cannot be part of a file name on Windows.
#[cfg(not(windows))]
#[test]
fn testFromPathWithFileUriKeepsEncodedBackslashes() {
    let dir = TempDir::new();
    let path = dir.put("a\\b.txt", b"right");
    dir.put("ab.txt", b"wrong");

    let uri = format!("file://{}", path.replace('\\', "%5C"));
    let file = InputFile::from_path(uri.as_bytes()).expect("fromPath");

    assert_eq!(realpath(&path), file.get_real_path());
    assert_eq!(b"right".to_vec(), file.get_contents().expect("contents"));
}

/// The file is not in the working directory here, which the tests share:
/// the host is refused before the file is looked for.
#[test]
fn testFromPathRejectsFileUriWithRemoteHost() {
    assert_invalid_file(
        InputFile::from_path(b"file://otherhost/f.txt"),
        "Remote file URI \"file://otherhost/f.txt\" is not supported.",
    );
}
