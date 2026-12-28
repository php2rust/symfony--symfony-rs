//! Port of Symfony\Component\HttpFoundation\Session\Storage\Handler\NativeFileSessionHandler.php:
//! PHP's files handler (`\SessionHandler`) on a save path of its own,
//! whose directory is created when missing.
//!
//! The save path is `[N;[MODE;]]DIR`; more than two `;` is refused.
//! Making the handler sets `session.save_path` and `session.save_handler`
//! (`files`), as PHP's constructor does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/Handler/NativeFileSessionHandler.php

use std::path::Path;
use std::sync::Arc;
use std::{fs, io};

use php2rs_compatibility_tools::value::path::to_path;
use php2rs_compatibility_tools::value::{PhpString, Value};

use super::{
    ClearableSessionHandlerInterface, HandlerResult, SessionHandlerInterface, SessionIdInterface,
};
use crate::exception::{Class, Error, Result};
use crate::php_session::{SessionHandler, ini_get, ini_set};
use crate::streamed_response::Throwable;

/// `NativeFileSessionHandler::class`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\NativeFileSessionHandler";

/// `new NativeFileSessionHandler($savePath)`.
#[derive(Debug, Default)]
pub struct NativeFileSessionHandler {
    handler: SessionHandler,
}

fn is_dir(path: &[u8]) -> bool {
    to_path(path).is_some_and(|p| p.is_dir())
}

/// The prefix is hardcoded by PHP's files save handler; `session.name` only
/// renames the cookie.
const SESSION_FILE_PREFIX: &[u8] = b"sess_";

/// Deletes the session files of a directory and its subdirectories. A
/// symbolic link is deleted, not followed.
fn clear_directory(directory: &Path) -> HandlerResult<()> {
    let refused = |e: io::Error| directory_error(directory, &e);
    for entry in fs::read_dir(directory).map_err(refused)? {
        let entry = entry.map_err(refused)?;
        if entry.file_type().map_err(refused)?.is_dir() {
            clear_directory(&entry.path())?;
        } else if entry
            .file_name()
            .as_encoded_bytes()
            .starts_with(SESSION_FILE_PREFIX)
        {
            // unlink() of a file that another process already removed only warns
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}

/// `strerror()`, without Rust's `(os error N)`.
fn os_message(error: &io::Error) -> String {
    let text = error.to_string();
    match text.find(" (os error") {
        Some(end) => text[..end].to_owned(),
        None => text,
    }
}

/// The `\UnexpectedValueException` of `RecursiveDirectoryIterator` for a
/// directory it cannot read.
fn directory_error(directory: &Path, error: &io::Error) -> Throwable {
    Arc::new(Error::new(
        Class::PhpUnexpectedValue,
        format!(
            "RecursiveDirectoryIterator::__construct({}): Failed to open directory: {}",
            directory.display(),
            os_message(error)
        ),
    ))
}

impl NativeFileSessionHandler {
    /// `$savePath` (`session.save_path` by default).
    pub fn new(save_path: Option<&[u8]>) -> Result<Self> {
        let save_path = save_path.map_or_else(
            || ini_get("save_path").unwrap_or_default().as_bytes().to_vec(),
            <[u8]>::to_vec,
        );
        let mut base_dir = save_path.clone();
        let count = save_path.split(|b| *b == b';').count() - 1;
        if count > 0 {
            if count > 2 {
                return Err(Error::new(
                    Class::PhpInvalidArgument,
                    format!(
                        "Invalid argument $savePath '{}'.",
                        String::from_utf8_lossy(&save_path)
                    ),
                ));
            }
            // characters after last ';' are the path
            let last = save_path.iter().rposition(|b| *b == b';').unwrap_or(0);
            base_dir = save_path[last..]
                .iter()
                .skip_while(|b| **b == b';')
                .copied()
                .collect();
        }
        if Value::String(PhpString::from(base_dir.clone())).is_truthy()
            && !is_dir(&base_dir)
            && to_path(&base_dir).is_none_or(|p| std::fs::create_dir_all(p).is_err())
            && !is_dir(&base_dir)
        {
            return Err(Error::new(
                Class::PhpRuntime,
                format!(
                    "Session Storage was not able to create directory \"{}\".",
                    String::from_utf8_lossy(&base_dir)
                ),
            ));
        }
        if ini_get("save_path").is_none_or(|p| p.as_bytes() != save_path.as_slice()) {
            ini_set("save_path", save_path);
        }
        if ini_get("save_handler").is_none_or(|h| h.as_bytes() != b"files") {
            ini_set("save_handler", "files");
        }
        Ok(Self::default())
    }
}

impl ClearableSessionHandlerInterface for NativeFileSessionHandler {
    fn clear(&self) -> HandlerResult<()> {
        let save_path = ini_get("save_path").unwrap_or_default();
        let save_path = save_path.as_bytes();
        // characters after last ';' are the path
        let directory = save_path
            .iter()
            .rposition(|b| *b == b';')
            .map_or(save_path, |last| &save_path[last + 1..]);
        match to_path(directory) {
            Some(directory) => clear_directory(&directory),
            None => Ok(()),
        }
    }
}

impl SessionHandlerInterface for NativeFileSessionHandler {
    fn as_clearable(&self) -> Option<&dyn ClearableSessionHandlerInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn open(&self, save_path: &[u8], session_name: &[u8]) -> HandlerResult<bool> {
        self.handler.open(save_path, session_name)
    }

    fn close(&self) -> HandlerResult<bool> {
        self.handler.close()
    }

    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        self.handler.read(session_id)
    }

    fn write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        self.handler.write(session_id, data)
    }

    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.handler.destroy(session_id)
    }

    fn gc(&self, max_lifetime: i64) -> HandlerResult<Option<i64>> {
        self.handler.gc(max_lifetime)
    }

    fn as_session_id(&self) -> Option<&dyn SessionIdInterface> {
        Some(self)
    }

    fn is_native(&self) -> bool {
        true
    }
}

impl SessionIdInterface for NativeFileSessionHandler {
    fn create_sid(&self) -> HandlerResult<PhpString> {
        self.handler.create_sid()
    }
}
