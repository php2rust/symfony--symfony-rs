//! Port of `PhpExecutableFinderTest`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process Tests/PhpExecutableFinderTest.php

use php2rs_rustfony_process::PhpExecutableFinder;
use php2rs_rustfony_process::env::{getenv, putenv};

/// `putenv('PHP_BINARY='.$originalPhpBinary)` at the end of a test.
struct RestorePhpBinary(Option<Vec<u8>>);

impl Drop for RestorePhpBinary {
    fn drop(&mut self) {
        let original = self
            .0
            .as_deref()
            .map_or_default(|v| String::from_utf8_lossy(v).into_owned());
        putenv("PHP_BINARY", Some(&original));
    }
}

#[test]
fn testNotExitsBinaryFile() {
    let f = PhpExecutableFinder::new();

    let _restore = RestorePhpBinary(getenv("PHP_BINARY"));
    putenv("PHP_BINARY", Some("/usr/local/php/bin/php-invalid"));

    assert_eq!(
        None,
        f.find(true),
        "::find() returns false because of not exist file"
    );
    assert_eq!(
        None,
        f.find(false),
        "::find(false) returns false because of not exist file"
    );
}

/// Directories are not executable on Windows (upstream skips it there).
#[cfg(unix)]
#[test]
fn testFindWithExecutableDirectory() {
    let _restore = RestorePhpBinary(getenv("PHP_BINARY"));

    let executable_directory_path = format!(
        "{}/PhpExecutableFinderTest_testFindWithExecutableDirectory",
        std::env::temp_dir().display()
    );
    let _ = std::fs::create_dir(&executable_directory_path);
    assert!(rustix::fs::access(&executable_directory_path, rustix::fs::Access::EXEC_OK).is_ok());
    putenv("PHP_BINARY", Some(&executable_directory_path));

    assert_eq!(None, PhpExecutableFinder::new().find(true));
}
