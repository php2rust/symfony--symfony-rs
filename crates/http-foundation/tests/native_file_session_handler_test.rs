//! Session/Storage/Handler/NativeFileSessionHandlerTest.php at
//! symfony/http-foundation v8.2.2. Names and assertions are PHPUnit's;
//! each test runs on a thread of its own (PHPUnit: a process of its own),
//! under a directory of its own in the system's temporary one. Each data
//! set of the provider is a case of the same test.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/NativeFileSessionHandlerTest.php

use std::sync::Arc;

use native_session::{SavePath, TestResult};
use php2rs_compatibility_tools::value::path::from_path;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_http_foundation::php_session::ini_get;
use php2rs_rustfony_http_foundation::session::storage::handler::ClearableSessionHandlerInterface;
use php2rs_rustfony_http_foundation::session::storage::handler::native_file_session_handler::NativeFileSessionHandler;
use php2rs_rustfony_http_foundation::session::storage::native_session_storage::{
    NativeSessionStorage, SaveHandler,
};

use crate::native_session;

fn name_testing() -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("name", Value::string("TESTING"));
    options
}

#[test]
fn testConstruct() -> TestResult {
    let base = SavePath::unique("native-file");
    std::fs::create_dir_all(&base)?;
    let base_bytes = from_path(&base);
    NativeSessionStorage::new(
        &name_testing(),
        Some(SaveHandler::Handler(Arc::new(
            NativeFileSessionHandler::new(Some(&base_bytes))?,
        ))),
        None,
    )?;
    assert_eq!(Some(PhpString::from("user")), ini_get("save_handler"));
    assert_eq!(Some(PhpString::from(base_bytes)), ini_get("save_path"));
    assert_eq!(Some(PhpString::from("TESTING")), ini_get("name"));
    std::fs::remove_dir_all(&base)?;
    Ok(())
}

#[test]
fn testConstructSavePath() -> TestResult {
    let base = SavePath::unique("native-file");
    let base = from_path(&base);
    let base = String::from_utf8(base)?;
    for (save_path, expected_save_path, path) in [
        (
            format!("{base}/foo"),
            format!("{base}/foo"),
            format!("{base}/foo"),
        ),
        (
            format!("5;{base}/foo"),
            format!("5;{base}/foo"),
            format!("{base}/foo"),
        ),
        (
            format!("5;0600;{base}/foo"),
            format!("5;0600;{base}/foo"),
            format!("{base}/foo"),
        ),
    ] {
        NativeFileSessionHandler::new(Some(save_path.as_bytes()))?;
        assert_eq!(
            Some(PhpString::from(expected_save_path)),
            ini_get("save_path")
        );
        assert!(std::path::Path::new(&path).is_dir());
        std::fs::remove_dir(&path)?;
    }
    let _ = std::fs::remove_dir(&base);
    Ok(())
}

#[test]
fn testConstructException() -> TestResult {
    let error = NativeFileSessionHandler::new(Some(b"something;invalid;with;too-many-args"))
        .err()
        .ok_or("expected an InvalidArgumentException")?;
    assert!(error.is_a("InvalidArgumentException"));
    Ok(())
}

#[test]
fn testConstructDefault() -> TestResult {
    let path = ini_get("save_path");
    NativeSessionStorage::new(
        &name_testing(),
        Some(SaveHandler::Handler(Arc::new(
            NativeFileSessionHandler::new(None)?,
        ))),
        None,
    )?;
    assert_eq!(path, ini_get("save_path"));
    Ok(())
}

#[test]
fn testClearDeletesSessionFiles() -> TestResult {
    let save_path = SavePath::unique("native-file-clear");
    std::fs::create_dir_all(&save_path)?;
    for name in ["sess_abc123", "sess_def456", "not_a_session.txt"] {
        std::fs::write(save_path.join(name), "")?;
    }

    let handler = NativeFileSessionHandler::new(Some(&from_path(&save_path)))?;
    handler.clear().map_err(|x| x.to_string())?;

    assert!(!save_path.join("sess_abc123").exists());
    assert!(!save_path.join("sess_def456").exists());
    assert!(save_path.join("not_a_session.txt").exists());
    std::fs::remove_dir_all(&save_path)?;
    Ok(())
}

/// On Windows, a symlink needs extra privileges: upstream skips the test.
#[cfg(unix)]
#[test]
fn testClearDeletesSymlinksButNotTheirTarget() -> TestResult {
    use std::os::unix::fs::symlink;

    let dir = SavePath::unique("native-file-links");
    let sessions = dir.join("sessions");
    let other = dir.join("other");
    std::fs::create_dir_all(&sessions)?;
    std::fs::create_dir_all(other.join("subdir"))?;
    std::fs::write(other.join("file.txt"), "")?;

    let links = ["sess_file_link", "sess_dir_link", "sess_dangling_link"];
    for (link, target) in links.iter().zip(["file.txt", "subdir", "missing"]) {
        symlink(other.join(target), sessions.join(link))?;
    }

    NativeFileSessionHandler::new(Some(&from_path(&sessions)))?
        .clear()
        .map_err(|x| x.to_string())?;

    assert!(other.join("file.txt").is_file());
    assert!(other.join("subdir").is_dir());
    for link in links {
        assert!(sessions.join(link).symlink_metadata().is_err(), "{link}");
    }
    std::fs::remove_dir_all(&dir)?;
    Ok(())
}
