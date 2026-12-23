//! `FlockStore`: locks with `flock()` on files in a directory.
//!
//! The file handle lives in the key's state, as in PHP, so a key locks
//! once per open file: two keys on one resource conflict even in one
//! process.
//!
//! Upstream: symfony/lock Store/FlockStore.php

use std::fs::{self, File, OpenOptions};
use std::sync::{Mutex, MutexGuard, PoisonError};

use php_value::{Key as ArrayKey, PhpArray, PhpObject, Value};

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::persisting_store_interface::{
    BlockingStoreInterface, PersistingStoreInterface, SharedLockStoreInterface,
};
use crate::php;

/// `FlockStore::class`, also the key state that holds the handle.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\FlockStore";

/// `FlockStore`.
#[derive(Clone, Debug)]
pub struct FlockStore {
    lock_path: String,
}

/// The open lock file a key holds (PHP's stream resource).
#[derive(Debug)]
pub struct FlockHandle {
    file: Mutex<Option<File>>,
}

impl FlockHandle {
    fn file(&self) -> MutexGuard<'_, Option<File>> {
        self.file.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `fclose($handle)`: closes the file, which drops its lock.
    fn close(&self) {
        self.file().take();
    }

    /// `flock($handle, LOCK_SH|LOCK_EX [| LOCK_NB])`; `held` when the
    /// handle has a lock already.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's private lock($key, $read, $blocking)"
    )]
    fn flock(&self, read: bool, blocking: bool, held: bool) -> bool {
        let guard = self.file();
        let Some(file) = guard.as_ref() else {
            return false;
        };
        // A Windows handle that holds a lock conflicts with its own new
        // lock, so a promotion or demotion drops the old one first. flock()
        // on other systems converts the lock, also not atomically.
        if cfg!(windows) && held {
            let _ = file.unlock();
        }
        match (read, blocking) {
            (false, false) => file.try_lock().is_ok(),
            (true, false) => file.try_lock_shared().is_ok(),
            (false, true) => file.lock().is_ok(),
            (true, true) => file.lock_shared().is_ok(),
        }
    }

    /// `flock($handle, LOCK_UN | LOCK_NB)`.
    fn unlock(&self) {
        if let Some(file) = self.file().as_ref() {
            // PHP ignores the result.
            let _ = file.unlock();
        }
    }
}

impl PhpObject for FlockHandle {
    fn class(&self) -> &'static str {
        "resource (stream)"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl FlockStore {
    /// `new FlockStore($lockPath)`: the directory of the lock files
    /// (`sys_get_temp_dir()` when `None`), created when missing.
    pub fn new(lock_path: Option<&str>) -> Result<Self> {
        let lock_path = lock_path.map_or_else(php::sys_get_temp_dir, ToOwned::to_owned);
        if !is_dir(&lock_path) {
            // `@mkdir($lockPath, 0777, true)`.
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true);
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o777);
            let created = builder.create(&lock_path).is_ok();
            if !created && !is_dir(&lock_path) {
                return Err(Exception::invalid_argument(format!(
                    "The FlockStore directory \"{lock_path}\" does not exists and cannot be created."
                )));
            }
        } else if !php::is_writable(&lock_path) {
            return Err(Exception::invalid_argument(format!(
                "The FlockStore directory \"{lock_path}\" is not writable."
            )));
        }
        Ok(Self { lock_path })
    }

    /// The directory of the lock files.
    pub fn lock_path(&self) -> &str {
        &self.lock_path
    }

    /// The lock file of `key`:
    /// `sf.<sanitized resource, 50 bytes>.<7 chars of its SHA-256>.lock`.
    pub fn file_name(&self, key: &Key) -> String {
        let resource = key.resource();
        let mut sanitized = Vec::new();
        let mut in_run = false;
        for &byte in resource.as_bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-') {
                sanitized.push(byte);
                in_run = false;
            } else if !in_run {
                sanitized.push(b'-');
                in_run = true;
            }
        }
        sanitized.truncate(50);
        let hash = php::base64_encode(&php::sha256(resource.as_bytes()));
        let hash: String = hash
            .chars()
            .take(7)
            .map(|c| if c == '/' { '_' } else { c })
            .collect();
        format!(
            "{}/sf.{}.{hash}.lock",
            self.lock_path,
            String::from_utf8_lossy(&sanitized)
        )
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's private lock($key, $read, $blocking)"
    )]
    fn lock(&self, key: &Key, read: bool, blocking: bool) -> Result<()> {
        // The lock is maybe already acquired.
        let handle = if let Some((state_read, state_handle)) = state(key) {
            // Check for promotion or demotion.
            if state_read == read {
                return Ok(());
            }
            key.remove_state(CLASS);
            Some(state_handle)
        } else {
            None
        };
        let held = handle.is_some();
        let handle = match handle {
            Some(handle) => handle,
            None => Value::new_object(FlockHandle {
                file: Mutex::new(Some(open(&self.file_name(key))?)),
            }),
        };
        let Some(lock_file) = handle_of(&handle) else {
            return Err(Exception::conflicted());
        };
        if !lock_file.flock(read, blocking, held) {
            lock_file.close();
            return Err(Exception::conflicted());
        }
        let mut state = PhpArray::new();
        state.insert(0_i64, Value::Bool(read));
        state.insert(1_i64, handle);
        key.set_state(CLASS, Value::Array(state));
        key.mark_unserializable();
        Ok(())
    }
}

fn is_dir(path: &str) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

/// `fopen($fileName, 'r+') ?: fopen($fileName, 'r')`, else a new file
/// (`'x'`, then `chmod 0666`), else the first two again (another process
/// made the file meanwhile).
fn open(file_name: &str) -> Result<File> {
    let existing = || {
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(file_name)
            .or_else(|_| File::open(file_name))
    };
    if let Ok(file) = existing() {
        return Ok(file);
    }
    if let Ok(file) = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file_name)
    {
        // PHP ignores chmod()'s result; on Windows 0666 leaves the new
        // file writable, as it is.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(file_name, fs::Permissions::from_mode(0o666));
        }
        return Ok(file);
    }
    if let Ok(file) = existing() {
        return Ok(file);
    }
    // Give some time for chmod() to complete.
    php::usleep(100);
    let error = match existing() {
        Ok(file) => return Ok(file),
        Err(error) => error,
    };
    Err(Exception::new(
        ExceptionClass::LockStorage,
        format!(
            "fopen({file_name}): Failed to open stream: {}",
            php::strerror(&error)
        ),
    ))
}

/// The key's `[$read, $handle]` state.
fn state(key: &Key) -> Option<(bool, Value)> {
    let Some(Value::Array(state)) = key.get_state(CLASS) else {
        return None;
    };
    let read = state
        .get(&ArrayKey::from(0_i64))
        .is_some_and(Value::is_truthy);
    let handle = state.get(&ArrayKey::from(1_i64)).cloned()?;
    Some((read, handle))
}

fn handle_of(handle: &Value) -> Option<&FlockHandle> {
    match handle {
        Value::Object(object) => object.downcast_ref::<FlockHandle>(),
        _ => None,
    }
}

impl PersistingStoreInterface for FlockStore {
    fn save(&self, key: &Key) -> Result<()> {
        self.lock(key, false, false)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        // The lock is maybe not acquired.
        let Some((_, handle)) = state(key) else {
            return Ok(());
        };
        if let Some(handle) = handle_of(&handle) {
            handle.unlock();
            handle.close();
        }
        key.remove_state(CLASS);
        Ok(())
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        Ok(key.has_state(CLASS))
    }

    fn put_off_expiration(&self, _key: &Key, _ttl: f64) -> Result<()> {
        // Do nothing: the flock locks forever.
        Ok(())
    }

    fn as_blocking(&self) -> Option<&dyn BlockingStoreInterface> {
        Some(self)
    }

    fn as_shared(&self) -> Option<&dyn SharedLockStoreInterface> {
        Some(self)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}

impl BlockingStoreInterface for FlockStore {
    fn wait_and_save(&self, key: &Key) -> Result<()> {
        self.lock(key, false, true)
    }
}

impl SharedLockStoreInterface for FlockStore {
    fn save_read(&self, key: &Key) -> Result<()> {
        self.lock(key, true, false)
    }
}

impl FlockStore {
    /// `waitAndSaveRead($key)` (`FlockStore` has it without declaring
    /// `BlockingSharedLockStoreInterface`, so `Lock` never calls it).
    pub fn wait_and_save_read(&self, key: &Key) -> Result<()> {
        self.lock(key, true, true)
    }
}
