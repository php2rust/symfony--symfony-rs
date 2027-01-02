//! `FlockStore`: locks with `flock()` on files in a directory.
//!
//! The file handle lives in the key's state, as in PHP, so a key locks
//! once per open file: two keys on one resource conflict even in one
//! process.
//!
//! Upstream: symfony/lock Store/FlockStore.php

use std::fs::{self, File, OpenOptions};
use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key as ArrayKey, PhpArray, PhpObject, Value};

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
    /// The key state of the lock: a `CombinedStore` can lock the same key
    /// in several directories.
    state_key: String,
    remove_on_release: bool,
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

    /// Whether the open file is the one at `path`, by the device and inode
    /// numbers: also on NFS, where a removed file that is still open
    /// survives under a `.nfsXXXX` name.
    #[cfg(unix)]
    fn is_at(&self, path: &str) -> std::io::Result<bool> {
        use std::os::unix::fs::MetadataExt;
        let guard = self.file();
        let Some(file) = guard.as_ref() else {
            return Ok(false);
        };
        let own = file.metadata()?;
        Ok(fs::metadata(path).is_ok_and(|at| own.dev() == at.dev() && own.ino() == at.ino()))
    }

    /// Whether the open file is the one at `path`, by the volume and file
    /// numbers.
    #[cfg(windows)]
    fn is_at(&self, path: &str) -> std::io::Result<bool> {
        let guard = self.file();
        let Some(file) = guard.as_ref() else {
            return Ok(false);
        };
        let own = same_file::Handle::from_file(file.try_clone()?)?;
        Ok(same_file::Handle::from_path(path).is_ok_and(|at| own == at))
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
                    "The FlockStore directory \"{lock_path}\" does not exist and cannot be created."
                )));
            }
        } else if !php::is_writable(&lock_path) {
            return Err(Exception::invalid_argument(format!(
                "The FlockStore directory \"{lock_path}\" is not writable."
            )));
        }
        Ok(Self {
            state_key: format!("{CLASS}:{lock_path}"),
            lock_path,
            remove_on_release: false,
        })
    }

    /// `new FlockStore($lockPath, $removeOnRelease)`: whether the release
    /// of an exclusive lock removes its file, which suits many distinct
    /// locks (one per database row, for example). The store then checks
    /// that the file it locked is still the one at its path, and tries
    /// again on the new file otherwise. Shared locks keep their file. All
    /// processes that share a lock directory must use the same setting.
    #[must_use]
    pub fn with_remove_on_release(mut self, remove_on_release: bool) -> Self {
        self.remove_on_release = remove_on_release;
        self
    }

    /// Whether the release of an exclusive lock removes its file.
    pub fn remove_on_release(&self) -> bool {
        self.remove_on_release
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
        let previous = self.state(key);
        if let Some((state_read, _)) = &previous {
            // Check for promotion or demotion.
            if *state_read == read {
                return Ok(());
            }
            key.remove_state(&self.state_key);
        }
        let mut handle = previous.map(|(_, handle)| handle);
        let mut held = handle.is_some();
        let file_name = self.file_name(key);

        let handle = loop {
            let current = match handle.take() {
                Some(handle) => handle,
                None => Value::new_object(FlockHandle {
                    file: Mutex::new(Some(self.open_file(&file_name, blocking)?)),
                }),
            };
            let Some(lock_file) = handle_of(&current) else {
                return Err(Exception::conflicted());
            };
            if !lock_file.flock(read, blocking, held) {
                lock_file.close();
                return Err(Exception::conflicted());
            }
            if !self.remove_on_release {
                break current;
            }

            // Another process may have removed the file, and a new one may have been created at its path, while this one was waiting for the lock.
            // The handle would then point to a file the path does not resolve to anymore, and two processes could hold the lock at the same time.
            let Ok(same) = lock_file.is_at(&file_name) else {
                lock_file.unlock();
                lock_file.close();
                return Err(Exception::new(
                    ExceptionClass::LockStorage,
                    "Unable to read the status of the lock file.",
                ));
            };
            if same {
                break current;
            }

            lock_file.unlock();
            lock_file.close();
            held = false;

            // A non-blocking acquire does not wait, so report the contention instead of retrying.
            if !blocking {
                return Err(Exception::conflicted());
            }
        };

        let mut state = PhpArray::new();
        state.insert(0_i64, Value::Bool(read));
        state.insert(1_i64, handle);
        state.insert(2_i64, Value::from(file_name));
        key.set_state(&self.state_key, Value::Array(state));
        key.mark_unserializable();
        Ok(())
    }

    /// The key's `[$read, $handle]`, of its `[$read, $handle, $fileName]`
    /// state.
    fn state(&self, key: &Key) -> Option<(bool, Value)> {
        let Some(Value::Array(state)) = key.get_state(&self.state_key) else {
            return None;
        };
        let read = state
            .get(&ArrayKey::from(0_i64))
            .is_some_and(Value::is_truthy);
        let handle = state.get(&ArrayKey::from(1_i64)).cloned()?;
        Some((read, handle))
    }

    /// The `$fileName` of the key's state.
    fn locked_file_name(&self, key: &Key) -> Option<String> {
        let Some(Value::Array(state)) = key.get_state(&self.state_key) else {
            return None;
        };
        match state.get(&ArrayKey::from(2_i64)) {
            Some(Value::String(name)) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        }
    }

    /// `openFile($fileName, $blocking)`: when files are removed on
    /// release, other processes may remove and create the file between the
    /// attempts, so it tries again (longer for a caller that waits for the
    /// lock anyway).
    fn open_file(&self, file_name: &str, blocking: bool) -> Result<File> {
        let retries = if blocking { 50 } else { 10 };
        let mut retry = 0_u32;
        loop {
            match open(file_name) {
                Ok(file) => return Ok(file),
                Err(error) if !self.remove_on_release || retry >= retries => return Err(error),
                Err(_) => {}
            }
            php::usleep((1000_i64 << retry.min(7)).min(100_000));
            retry += 1;
        }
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
        let Some((read, handle)) = self.state(key) else {
            return Ok(());
        };
        // Removing the file while the lock is still held lets a process waiting for the lock detect the removal once it acquires it.
        // A shared lock keeps its file: other processes may hold it too, and would keep holding the removed file while a new one gets created.
        if self.remove_on_release
            && !read
            && let Some(file_name) = self.locked_file_name(key)
        {
            let _ = fs::remove_file(file_name);
        }
        if let Some(handle) = handle_of(&handle) {
            handle.unlock();
            handle.close();
        }
        key.remove_state(&self.state_key);
        Ok(())
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        Ok(key.has_state(&self.state_key))
    }

    fn put_off_expiration(&self, key: &Key, _ttl: f64) -> Result<()> {
        if !self.exists(key)? {
            return Err(Exception::conflicted());
        }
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
