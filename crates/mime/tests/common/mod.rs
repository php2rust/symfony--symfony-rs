//! AbstractMimeTypeGuesserTestCase.php at symfony/mime
//! 8d1232052c9cdef170ed9608b3147bca4f61ff69: the tests every guesser's
//! test class inherits, as functions of the guesser. `markTestSkipped()`
//! is a return with a note on stderr, under upstream's own conditions.
//! The fixtures are upstream's `Tests/Fixtures`, copied.
//!
//! Upstream: symfony/mime Tests/AbstractMimeTypeGuesserTestCase.php
#![allow(dead_code)]

use std::io::{self, Read, Seek, SeekFrom};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_rustfony_mime::stream::Stream;
use php2rs_rustfony_mime::{Class, MimeTypeGuesser};

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A test's `...ToStringGadget` object: a class with `__toString()`.
/// Rust defines no such class, so `unserialize()` reads it as PHP reads
/// an object of a class it does not know, and no PHP code ever runs.
pub fn gadget(class: &str) -> php2rs_compatibility_tools::value::Value {
    php2rs_compatibility_tools::value::object::StringableObject::object(class, "")
}

/// `new \stdClass()`.
pub fn std_class() -> php2rs_compatibility_tools::value::Value {
    php2rs_compatibility_tools::value::object::StdClass::object(
        php2rs_compatibility_tools::value::PhpArray::new(),
    )
}

/// `new Headers()` as `serialize()` writes it.
pub fn new_headers() -> php2rs_compatibility_tools::value::Value {
    php2rs_rustfony_mime::serialization::headers_object(
        &php2rs_rustfony_mime::header::Headers::default(),
    )
}

/// `__DIR__.'/Fixtures'`.
pub fn fixtures() -> String {
    format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR"))
}

pub fn fixture(name: &str) -> Vec<u8> {
    format!("{}/{name}", fixtures()).into_bytes()
}

/// `if (!$guesser->isGuesserSupported()) $this->markTestSkipped(...)`.
pub fn skipped_unsupported(guesser: &dyn MimeTypeGuesser) -> bool {
    let unsupported = !guesser.is_guesser_supported();
    if unsupported {
        eprintln!("skipped: Guesser is not supported");
    }
    unsupported
}

pub fn guess_with_leading_dash(guesser: &dyn MimeTypeGuesser) -> TestResult {
    if skipped_unsupported(guesser) {
        return Ok(());
    }
    // chdir() is the process's: every test that calls this moves to the
    // same directory, and no other test reads a relative path, so the
    // directory is not restored (a restore could race another test here).
    std::env::set_current_dir(format!("{}/mimetypes", fixtures()))?;
    assert_eq!(
        Some("image/gif".to_string()),
        guesser.guess_mime_type(b"-test")?
    );
    Ok(())
}

pub fn guess_image_without_extension(guesser: &dyn MimeTypeGuesser) -> TestResult {
    if skipped_unsupported(guesser) {
        return Ok(());
    }
    assert_eq!(
        Some("image/gif".to_string()),
        guesser.guess_mime_type(&fixture("mimetypes/test"))?
    );
    Ok(())
}

pub fn guess_image_with_directory(guesser: &dyn MimeTypeGuesser) {
    if skipped_unsupported(guesser) {
        return;
    }
    let error = guesser
        .guess_mime_type(&fixture("mimetypes/directory"))
        .expect_err("InvalidArgumentException");
    assert!(error.is_a("InvalidArgumentException"), "{error}");
}

pub fn guess_image_with_known_extension(guesser: &dyn MimeTypeGuesser) -> TestResult {
    if skipped_unsupported(guesser) {
        return Ok(());
    }
    assert_eq!(
        Some("image/gif".to_string()),
        guesser.guess_mime_type(&fixture("mimetypes/test.gif"))?
    );
    Ok(())
}

pub fn guess_file_with_unknown_extension(guesser: &dyn MimeTypeGuesser) -> TestResult {
    if skipped_unsupported(guesser) {
        return Ok(());
    }
    assert_eq!(
        Some("application/octet-stream".to_string()),
        guesser.guess_mime_type(&fixture("mimetypes/.unknownextension"))?
    );
    Ok(())
}

pub fn guess_with_duplicated_file_type(guesser: &dyn MimeTypeGuesser) -> TestResult {
    if skipped_unsupported(guesser) {
        return Ok(());
    }
    assert_eq!(
        Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document".to_string()),
        guesser.guess_mime_type(&fixture("test.docx"))?
    );
    Ok(())
}

pub fn guess_with_incorrect_path(guesser: &dyn MimeTypeGuesser) {
    if skipped_unsupported(guesser) {
        return;
    }
    let error = guesser
        .guess_mime_type(&fixture("mimetypes/not_here"))
        .expect_err("InvalidArgumentException");
    assert!(error.is_a("InvalidArgumentException"), "{error}");
    assert_eq!(Class::InvalidArgument, error.class());
}

pub fn guess_with_non_readable_path(guesser: &dyn MimeTypeGuesser) -> TestResult {
    if skipped_unsupported(guesser) {
        return Ok(());
    }
    if cfg!(windows) {
        eprintln!("skipped: Cannot verify chmod operations on Windows");
        return Ok(());
    }
    let user = std::env::var("USER").unwrap_or_default();
    if user.is_empty() || user == "root" {
        eprintln!("skipped: This test will fail if run under superuser");
        return Ok(());
    }
    non_readable(guesser)
}

#[cfg(unix)]
fn non_readable(guesser: &dyn MimeTypeGuesser) -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    // one file per guesser type, so parallel tests do not share it
    let path = format!(
        "{}/to_delete_{}",
        std::env::temp_dir().display(),
        std::process::id()
    );
    std::fs::write(&path, b"")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o333))?;
    let mode = std::fs::metadata(&path)?.permissions().mode();
    if format!("{mode:o}").ends_with("0333") {
        let error = guesser
            .guess_mime_type(path.as_bytes())
            .expect_err("InvalidArgumentException");
        assert!(error.is_a("InvalidArgumentException"), "{error}");
    } else {
        eprintln!("skipped: Cannot verify chmod operations, change of file permissions failed");
    }
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666));
    let _ = std::fs::remove_file(&path);
    Ok(())
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "same signature as the Unix test")]
fn non_readable(_guesser: &dyn MimeTypeGuesser) -> TestResult {
    Ok(())
}

/// `assertStringMatchesFormat()` with `%s` (anything but a line end).
pub fn assert_matches_format(format: &str, subject: &str) {
    let mut pattern = String::from("/^");
    for (i, piece) in format.split("%s").enumerate() {
        if i > 0 {
            pattern.push_str("[^\\r\\n]+");
        }
        for c in piece.chars() {
            if "\\^$.|?*+()[]{}/-".contains(c) {
                pattern.push('\\');
            }
            pattern.push(c);
        }
    }
    pattern.push_str("$/s");
    let pcre = Pcre::new(pattern.as_bytes()).unwrap();
    assert!(pcre.is_match(subject.as_bytes()).unwrap(), "{subject}");
}

/// A stream whose reads fail, as with a stream filter that gives
/// `PSFS_ERR_FATAL` (`createFailingStream()`).
pub fn failing_stream() -> Stream {
    struct Failing;
    impl Read for Failing {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("PSFS_ERR_FATAL"))
        }
    }
    impl Seek for Failing {
        fn seek(&mut self, _: SeekFrom) -> io::Result<u64> {
            Ok(0)
        }
    }
    Stream::seekable(Failing)
}

/// `popen('echo ...', 'r')`: a stream that only goes forward.
pub fn pipe(content: impl Into<Vec<u8>>) -> Stream {
    Stream::forward(io::Cursor::new(content.into()))
}

/// The reading end of a socket pair that does not block, where the other
/// end wrote `partial` and stays open.
pub fn stalled_stream() -> Stream {
    struct Stalled(&'static [u8]);
    impl Read for Stalled {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            self.0.read(buffer)
        }
    }
    Stream::forward(Stalled(b"partial"))
}
