//! Port of Symfony\Component\Cache\Traits\FilesystemCommonTrait.php: the
//! directory of a filesystem pool, the two-level tree of hashed file
//! names, atomic writes through a temporary file, and the `doClear()`,
//! `doDelete()` and `__destruct()` that `FilesystemAdapter` and
//! `PhpFilesAdapter` share.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/FilesystemCommonTrait.php

use std::io::Write as _;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use psr_cache::Throwable;
use sha2::Digest as _;
use symfony_filesystem::php as fs;
use symfony_finder::fs as finder;

use crate::exception::{Exception, Kind};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn shown(text: &[u8]) -> String {
    String::from_utf8_lossy(text).into_owned()
}

/// The state `FilesystemCommonTrait` adds to a pool: `$directory` and
/// `$tmpSuffix`, and `static::class` for the file names.
#[derive(Debug)]
pub struct FilesystemCommon {
    /// `static::class`.
    class: &'static str,
    /// `$this->directory`, with a trailing `/`.
    directory: Vec<u8>,
    /// `$this->tmpSuffix`.
    tmp_suffix: Mutex<Option<Vec<u8>>>,
}

impl FilesystemCommon {
    /// `init($namespace, $directory)`. Errs when the namespace holds a
    /// character other than `[-+_.A-Za-z0-9]`.
    pub(crate) fn init(
        class: &'static str,
        namespace: &[u8],
        directory: &[u8],
    ) -> Result<Self, Throwable> {
        let mut directory = if directory.is_empty() {
            let mut dir = fs::sys_get_temp_dir();
            dir.extend_from_slice(b"/symfony-cache");
            dir
        } else {
            finder::realpath(directory)
                .filter(|real| !real.is_empty())
                .unwrap_or_else(|| directory.to_vec())
        };
        if namespace.is_empty() {
            directory.extend_from_slice(b"/@");
        } else {
            if let Some(&c) = namespace
                .iter()
                .find(|&&c| !(c.is_ascii_alphanumeric() || b"-+_.".contains(&c)))
            {
                return Err(Exception::invalid_argument(format!(
                    "Namespace contains \"{}\" but only characters in [-+_.A-Za-z0-9] are allowed.",
                    shown(&[c])
                )));
            }
            directory.push(b'/');
            directory.extend_from_slice(namespace);
        }
        if !finder::is_dir(&directory) {
            // @mkdir(): the warning is silenced
            let _ = fs::mkdir_recursive(&directory, 0o777);
        }
        directory.push(b'/');
        Ok(Self {
            class,
            directory,
            tmp_suffix: Mutex::new(None),
        })
    }

    /// The directory the files are in (with a trailing `/`).
    pub fn directory(&self) -> &[u8] {
        &self.directory
    }

    /// `getFile($id, $mkdir)`: the file of an id, in a two-level directory
    /// named after its hash (created when `mkdir`).
    pub fn get_file(&self, id: &[u8], mkdir: bool) -> Vec<u8> {
        self.get_file_in(id, mkdir, None)
    }

    /// `getFile($id, $mkdir, $directory)`: in another directory than the
    /// pool's (`None`), which ends with a `/`.
    pub fn get_file_in(&self, id: &[u8], mkdir: bool, directory: Option<&[u8]>) -> Vec<u8> {
        // The hash must resist collisions, or two ids could share the same file
        let mut input = self.class.as_bytes().to_vec();
        input.extend_from_slice(id);
        let hash = sha2::Sha256::digest(&input);
        let hash: Vec<u8> = php2rs_compatibility_tools::value::base64::encode(&hash)
            .into_bytes()
            .into_iter()
            .map(|c| if c == b'/' { b'-' } else { c })
            .collect();
        let mut dir = directory.unwrap_or(&self.directory).to_vec();
        dir.push(hash[0].to_ascii_uppercase());
        dir.push(b'/');
        dir.push(hash[1].to_ascii_uppercase());
        dir.push(b'/');
        if mkdir && !finder::is_dir(&dir) {
            let _ = fs::mkdir_recursive(&dir, 0o777);
        }
        dir.extend_from_slice(&hash[2..22]);
        dir
    }

    /// `scanHashDir($directory)`: the files of the hashed directories.
    pub(crate) fn scan_hash_dir(&self) -> Vec<Vec<u8>> {
        Self::scan_hash_dir_in(&self.directory)
    }

    /// `scanHashDir($directory)` of another directory (ending with a `/`).
    pub(crate) fn scan_hash_dir_in(directory: &[u8]) -> Vec<Vec<u8>> {
        let directory = &directory.to_vec();
        let mut files = Vec::new();
        if !finder::is_dir(directory) {
            return files;
        }
        let chars = b"+-ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
        for &i in chars {
            let mut first = directory.clone();
            first.push(i);
            if !finder::is_dir(&first) {
                continue;
            }
            for &j in chars {
                let mut dir = first.clone();
                dir.push(b'/');
                dir.push(j);
                if !finder::is_dir(&dir) {
                    continue;
                }
                let Some(path) = php2rs_compatibility_tools::value::path::to_path(&dir) else {
                    continue;
                };
                let Ok(entries) = std::fs::read_dir(path) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let mut file = dir.clone();
                    file.push(b'/');
                    file.extend(php2rs_compatibility_tools::value::path::from_os_string(
                        entry.file_name(),
                    ));
                    files.push(file);
                }
            }
        }
        files
    }

    /// `doClear($namespace)`, with the pool's `getFileKey()` and
    /// `doUnlink()`.
    pub(crate) fn do_clear(
        &self,
        namespace: &[u8],
        get_file_key: impl Fn(&[u8]) -> Vec<u8>,
        do_unlink: impl Fn(&[u8]) -> bool,
    ) -> bool {
        let mut ok = true;
        for file in self.scan_hash_dir() {
            if !namespace.is_empty() && !get_file_key(&file).starts_with(namespace) {
                continue;
            }
            ok = (do_unlink(&file) || !finder::file_exists(&file)) && ok;
        }
        ok
    }

    /// `doDelete($ids)`, with the pool's `doUnlink()`.
    pub(crate) fn do_delete(&self, ids: &[Vec<u8>], do_unlink: impl Fn(&[u8]) -> bool) -> bool {
        let mut ok = true;
        for id in ids {
            let file = self.get_file(id, false);
            ok = (!finder::is_file(&file) || do_unlink(&file) || !finder::file_exists(&file)) && ok;
        }
        ok
    }

    fn new_tmp_suffix() -> Result<Vec<u8>, Throwable> {
        let mut random = [0u8; 6];
        getrandom::fill(&mut random)
            .map_err(|e| Exception::new(Kind::Cache, e.to_string()).thrown())?;
        Ok(php2rs_compatibility_tools::value::base64::encode(&random)
            .into_bytes()
            .into_iter()
            .map(|c| if c == b'/' { b'-' } else { c })
            .collect())
    }

    /// `$this->tmpSuffix ??= ...`: the suffix of the temporary names.
    pub(crate) fn tmp_suffix(&self) -> Result<Vec<u8>, Throwable> {
        let mut suffix = lock(&self.tmp_suffix);
        if let Some(suffix) = suffix.as_ref() {
            return Ok(suffix.clone());
        }
        let new_suffix = Self::new_tmp_suffix()?;
        *suffix = Some(new_suffix.clone());
        Ok(new_suffix)
    }

    /// `write($file, $data, $expiresAt)`: writes a temporary file, sets
    /// its times, and renames it over the file. An error opening or
    /// writing it is thrown, as upstream's error handler throws.
    pub(crate) fn write(
        &self,
        file: &[u8],
        data: &[u8],
        expires_at: Option<i64>,
    ) -> Result<bool, Throwable> {
        let thrown = |message: String| Exception::new(Kind::Cache, message).thrown();
        let open = |tmp: &[u8]| -> Result<std::fs::File, std::io::Error> {
            let path = php2rs_compatibility_tools::value::path::to_path(tmp).ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory")
            })?;
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
        };
        let failed = |tmp: &[u8], e: &std::io::Error| {
            thrown(format!(
                "fopen({}): Failed to open stream: {}",
                shown(tmp),
                fs::reason(e)
            ))
        };
        let mut suffix = lock(&self.tmp_suffix);
        if suffix.is_none() {
            *suffix = Some(Self::new_tmp_suffix()?);
        }
        let mut tmp = self.directory.clone();
        tmp.extend_from_slice(suffix.as_deref().unwrap_or_default());
        let mut handle = match open(&tmp) {
            Ok(handle) => handle,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let new_suffix = Self::new_tmp_suffix()?;
                tmp.clone_from(&self.directory);
                tmp.extend_from_slice(&new_suffix);
                *suffix = Some(new_suffix);
                open(&tmp).map_err(|e| failed(&tmp, &e))?
            }
            Err(e) => return Err(failed(&tmp, &e)),
        };
        drop(suffix);
        let written = fwrite(&mut handle, data);
        drop(handle);
        match written {
            Ok(written) if written == data.len() => {}
            Ok(_) => {
                let _ = fs::unlink(&tmp);
                return Ok(false);
            }
            Err(message) => {
                let _ = fs::unlink(&tmp);
                return Err(thrown(message));
            }
        }
        // On Windows, keep the current time: OPcache needs a new mtime to see the changes made by another process
        if let Some(expires_at) = expires_at
            && !cfg!(windows)
        {
            let time = if expires_at == 0 {
                php2rs_compatibility_tools::value::clock::time() + 31_556_952 // 1 year in seconds
            } else {
                expires_at
            };
            let touched = fs::touch(&tmp, time);
            if let Some(warning) = touched.warning {
                let _ = fs::unlink(&tmp);
                return Err(thrown(warning));
            }
        }
        let retry_until = Instant::now() + Duration::from_secs(1);
        loop {
            let renamed = fs::rename(&tmp, file);
            let Some(warning) = renamed.warning else {
                if !renamed.value {
                    let _ = fs::unlink(&tmp);
                }
                return Ok(renamed.value);
            };
            if !cfg!(windows)
                || Instant::now() > retry_until
                || (!fs::is_writable(file) && finder::file_exists(file))
            {
                let _ = fs::unlink(&tmp);
                return Err(thrown(warning));
            }

            // Windows refuses to replace a file while another process has it open: retry for 1s
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The error `doSave()` throws when a value failed and the directory
    /// is not writable.
    pub(crate) fn not_writable(&self) -> Option<Throwable> {
        (!fs::is_writable(&self.directory)).then(|| {
            Exception::new(
                Kind::Cache,
                format!(
                    "Cache directory is not writable ({}).",
                    shown(&self.directory)
                ),
            )
            .thrown()
        })
    }

    /// The copy `clone` makes.
    pub(crate) fn duplicate(&self) -> Self {
        Self {
            class: self.class,
            directory: self.directory.clone(),
            tmp_suffix: Mutex::new(lock(&self.tmp_suffix).clone()),
        }
    }
}

/// `fwrite($handle, $data)`: the number of bytes written, or the message of
/// PHP's notice for a write that failed.
fn fwrite(handle: &mut std::fs::File, data: &[u8]) -> Result<usize, String> {
    let mut written = 0;
    while written < data.len() {
        match handle.write(&data[written..]) {
            Ok(0) => break,
            Ok(count) => written += count,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                return Err(format!(
                    "fwrite(): Write of {} bytes failed with errno={} {}",
                    data.len() - written,
                    e.raw_os_error().unwrap_or_default(),
                    fs::reason(&e)
                ));
            }
        }
    }
    Ok(written)
}

impl Drop for FilesystemCommon {
    /// `__destruct()`: removes the temporary file left behind.
    fn drop(&mut self) {
        if let Some(suffix) = lock(&self.tmp_suffix).as_deref() {
            let mut tmp = self.directory.clone();
            tmp.extend_from_slice(suffix);
            if finder::is_file(&tmp) {
                let _ = fs::unlink(&tmp);
            }
        }
    }
}
