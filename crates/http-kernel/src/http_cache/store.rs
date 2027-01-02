//! Port of Symfony\Component\HttpKernel\HttpCache\Store.php: the cache's
//! entries as files under a root directory. Metadata (the request headers
//! and the response headers of each variant of a URL) is PHP's
//! `serialize()` of an array, under the URL's key; bodies are under their
//! content digest.
//!
//! Differences from PHP:
//! - `flock()` is std's `File::try_lock()`; a lock is held by the open
//!   file, so a store dropped (or `cleanup()`) releases its locks.
//! - PHP keeps the locks of a parent process apart from a forked child
//!   (`getmypid()`); a Rust process does not fork, so there is no such
//!   check.
//! - `generateCacheKey()` and `generateContentDigest()`, protected in
//!   PHP, are not hooks a subclass can change.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//! Partially based on the Rack-Cache library by Ryan Tomayko (MIT).
//!
//! Upstream: symfony/http-kernel HttpCache/Store.php

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::File;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, clock};
use sha2::{Digest, Sha256};
use symfony_filesystem::php as fsphp;
use symfony_finder::fs;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag, Values};
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use super::store_interface::{Lock, StoreInterface};
use crate::controller::ResponseHandle;
use crate::exception::{PhpClass, PhpException, Throwable};
use crate::weak_map::WeakMap;

/// `\DIRECTORY_SEPARATOR`, as on Linux (the oracle's).
const SEPARATOR: u8 = b'/';

/// `HttpCache::BODY_EVAL_BOUNDARY_LENGTH`.
const BOUNDARY_LENGTH: usize = 24;

fn runtime(message: impl Into<PhpString>) -> Throwable {
    PhpException::new(PhpClass::RuntimeException, message).throwable()
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    std::sync::Arc::new(error)
}

/// One cached variant: the request headers it was stored for and the
/// response headers (with `X-Status`).
type Entry = (PhpArray, PhpArray);

#[derive(Default)]
struct State {
    /// `$this->keyCache`: the key of each request seen, by identity.
    key_cache: WeakMap<Request, PhpString>,
    /// `$this->locks`: the open lock files, by key.
    locks: BTreeMap<Vec<u8>, File>,
}

/// `Store`.
pub struct Store {
    root: PhpString,
    /// `$this->options['private_headers']`.
    private_headers: Vec<PhpString>,
    state: Mutex<State>,
}

/// Makes a stored response stale from now on. `Response::expire()` would
/// store an Age header that never grows, as the age of stored responses is
/// computed from their Date.
fn expire(response: &mut Response) -> symfony_http_foundation::exception::Result<()> {
    let now = clock::time();
    let max_age = response.get_max_age()?.unwrap_or_default();
    let date = |time| DateTimeImmutable::from_timestamp(time, 0, TimeZone::Offset(0));
    response.set_date(&date(now.saturating_sub(max_age)))?;
    if response.headers().has("Expires") {
        response.set_expires(Some(&date(now)))?;
    }
    Ok(())
}

/// `$headers` as a PHP array of lists.
fn headers_array(headers: impl IntoIterator<Item = (Key, Values)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, values) in headers {
        let list = PhpArray::list(
            values
                .into_iter()
                .map(|v| v.map_or(Value::Null, Value::string)),
        );
        array.insert(name, Value::Array(list));
    }
    array
}

/// `$array[$key][0]` as a string, when present.
fn first(array: &PhpArray, key: &str) -> Option<Value> {
    match array.get(&Key::from(key))? {
        Value::Array(list) => list.iter().next().map(|(_, v)| v.clone()),
        _ => None,
    }
}

/// `implode(', ', $values)` of header values.
fn implode(values: &[Option<PhpString>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        if let Some(v) = v {
            out.extend_from_slice(v.as_bytes());
        }
    }
    out
}

/// `$prefix.hash('sha256', $data)`.
fn sha256_key(prefix: &str, data: &[u8]) -> PhpString {
    let mut hex = String::from(prefix);
    for byte in Sha256::digest(data) {
        let _ = write!(hex, "{byte:02x}");
    }
    PhpString::from(hex)
}

impl Store {
    /// `new Store($root, $options)`: `private_headers` is `['Set-Cookie']`
    /// when `None`.
    ///
    /// # Errors
    ///
    /// `\RuntimeException` when the directory cannot be created.
    pub fn new(
        root: impl Into<PhpString>,
        private_headers: Option<Vec<PhpString>>,
    ) -> Result<Self, Throwable> {
        let root = root.into();
        if !fs::is_dir(root.as_bytes())
            && !fsphp::mkdir_recursive(root.as_bytes(), 0o777).value
            && !fs::is_dir(root.as_bytes())
        {
            return Err(runtime(format!(
                "Unable to create the store directory ({}).",
                root.to_string_lossy()
            )));
        }
        Ok(Self {
            root,
            private_headers: private_headers.unwrap_or_else(|| vec![PhpString::from("Set-Cookie")]),
            state: Mutex::new(State::default()),
        })
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `getPath($key)`.
    pub fn get_path(&self, key: &[u8]) -> PhpString {
        let part = |from: usize, len: Option<usize>| -> &[u8] {
            let from = from.min(key.len());
            let to = len.map_or(key.len(), |l| (from + l).min(key.len()));
            &key[from..to]
        };
        let mut path = self.root.as_bytes().to_vec();
        for (from, len) in [(0, Some(2)), (2, Some(2)), (4, Some(2)), (6, None)] {
            path.push(SEPARATOR);
            path.extend_from_slice(part(from, len));
        }
        PhpString::from(path)
    }

    /// `$this->getPath($key).'.lck'`.
    fn get_lock_path(&self, key: &[u8]) -> PhpString {
        PhpString::from([self.get_path(key).as_bytes(), b".lck"].concat())
    }

    /// `generateCacheKey($request)`.
    fn generate_cache_key(request: &mut Request) -> Result<PhpString, Throwable> {
        let mut key = request.get_uri().map_err(foundation)?.as_bytes().to_vec();
        if request.get_method().map_err(foundation)?.as_bytes() == b"QUERY" {
            // add null byte to separate the URI from the body and avoid boundary collisions
            // which could lead to cache poisoning
            // the content type is added as it tells how the body is read
            key.push(0);
            let content_type = request.headers().get("Content-Type", Some(""));
            key.extend_from_slice(content_type.unwrap_or_default().as_bytes());
            key.push(0);
            match request.get_content(false).map_err(foundation)? {
                ContentValue::String(content) => key.extend_from_slice(content.as_bytes()),
                ContentValue::Resource(_) => {}
            }
        }
        Ok(sha256_key("md", &key))
    }

    /// `getCacheKey($request)` (private in PHP; the tests reach it by
    /// reflection).
    ///
    /// # Errors
    ///
    /// What reading the request's URI throws.
    pub fn get_cache_key(&self, request: &RequestHandle) -> Result<PhpString, Throwable> {
        let known = self.state().key_cache.get(request);
        if let Some(key) = known {
            return Ok(key);
        }
        let key = request.with_mut(Self::generate_cache_key)?;
        self.state().key_cache.set(request, key.clone());
        Ok(key)
    }

    /// `generateContentDigest($response)`.
    fn generate_content_digest(content: &[u8]) -> PhpString {
        // all the entries with the same digest share one body file, so the hash must resist collisions
        sha256_key("en", content)
    }

    /// `requestsMatch($vary, $env1, $env2)`.
    fn requests_match(vary: &[u8], env1: &PhpArray, env2: &PhpArray) -> bool {
        if vary.is_empty() {
            return true;
        }
        for header in
            vary.split(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | b'\x0b' | b'\x0c' | b','))
        {
            // "Vary: *" always fails to match, see RFC 9111, section 4.1
            if header == b"*" {
                return false;
            }

            // preg_split() keeps the empty pieces at either end.
            let key: Vec<u8> = header
                .iter()
                .map(|&c| {
                    if c == b'_' {
                        b'-'
                    } else {
                        c.to_ascii_lowercase()
                    }
                })
                .collect();
            let key = Key::from_bytes(&key);
            let v1 = env1.get(&key).cloned().unwrap_or(Value::Null);
            let v2 = env2.get(&key).cloned().unwrap_or(Value::Null);
            if !v1.identical(&v2) {
                return false;
            }
        }
        true
    }

    /// `getMetadata($key)` (private in PHP; the tests reach it by
    /// reflection): the entries, as PHP's array.
    pub fn get_metadata(&self, key: &[u8]) -> PhpArray {
        let Some(entries) = self.load(key) else {
            return PhpArray::new();
        };
        let classes = Classes::new();
        let constants = php2rs_compatibility_tools::value::constants::Registry::default();
        match Unserializer::new(&classes, &constants).unserialize(entries.as_bytes()) {
            Ok(Some(Value::Array(array))) => array,
            _ => PhpArray::new(),
        }
    }

    /// The entries of `getMetadata()`, as pairs.
    fn entries(&self, key: &[u8]) -> Vec<Entry> {
        self.get_metadata(key)
            .iter()
            .filter_map(|(_, entry)| {
                let Value::Array(entry) = entry else {
                    return None;
                };
                let mut parts = entry.iter().map(|(_, v)| v);
                match (parts.next(), parts.next()) {
                    (Some(Value::Array(req)), Some(Value::Array(res))) => {
                        Some((req.clone(), res.clone()))
                    }
                    _ => None,
                }
            })
            .collect()
    }

    fn serialize_entries(entries: &[Entry]) -> PhpString {
        let list = PhpArray::list(entries.iter().map(|(req, res)| {
            Value::Array(PhpArray::list([
                Value::Array(req.clone()),
                Value::Array(res.clone()),
            ]))
        }));
        serialize(&Value::Array(list))
    }

    /// `load($key)`.
    fn load(&self, key: &[u8]) -> Option<PhpString> {
        let path = self.get_path(key);
        if !fs::is_file(path.as_bytes()) {
            return None;
        }
        fsphp::file_get_contents(path.as_bytes())
            .ok()
            .map(PhpString::from)
    }

    /// `save($key, $data, $overwrite)` (private in PHP; the cache tests
    /// reaches it by reflection).
    pub fn save(&self, key: &[u8], data: &[u8], overwrite: bool) -> bool {
        let path = self.get_path(key);
        if !overwrite && fs::file_exists(path.as_bytes()) {
            return true;
        }

        let dir = php2rs_compatibility_tools::value::path::dirname(path.as_bytes());
        if !fs::is_dir(&dir) && !fsphp::mkdir_recursive(&dir, 0o777).value && !fs::is_dir(&dir) {
            return false;
        }

        let Some(tmp_file) = fsphp::tempnam(
            &dir,
            php2rs_compatibility_tools::value::path::basename(path.as_bytes()),
        )
        .value
        else {
            return false;
        };
        let written = php2rs_compatibility_tools::value::path::to_path(&tmp_file)
            .is_some_and(|p| std::fs::write(p, data).is_ok());
        if !written || fsphp::file_get_contents(&tmp_file).ok().as_deref() != Some(data) {
            fsphp::unlink(&tmp_file);
            return false;
        }

        if !fsphp::rename(&tmp_file, path.as_bytes()).value {
            fsphp::unlink(&tmp_file);
            return false;
        }

        let _ = fsphp::chmod(path.as_bytes(), 0o666 & !fsphp::umask());
        true
    }

    /// `persistResponse($response)`.
    fn persist_response(response: &Response) -> PhpArray {
        let mut headers = headers_array(
            response
                .headers()
                .all()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone())),
        );
        headers.insert(
            "X-Status",
            Value::Array(PhpArray::list([Value::Int(response.get_status_code())])),
        );
        headers
    }

    /// `restoreResponse($headers, $path)`.
    fn restore_response(
        mut headers: PhpArray,
        path: Option<&[u8]>,
    ) -> Result<Option<ResponseHandle>, Throwable> {
        let status = match first(&headers, "X-Status") {
            Some(Value::Int(status)) => status,
            Some(other) => php2rs_compatibility_tools::value::numeric::int_cast(&other),
            None => 0,
        };
        headers.remove(&Key::from("X-Status"));
        let mut content: Option<PhpString> = None;

        if let Some(path) = path {
            headers.insert(
                "X-Body-File",
                Value::Array(PhpArray::list([Value::string(path)])),
            );
            headers.remove(&Key::from("x-body-file"));

            let eval = headers
                .get(&Key::from("X-Body-Eval"))
                .or_else(|| headers.get(&Key::from("x-body-eval")))
                .is_some_and(Value::is_truthy);
            if eval {
                let body = fsphp::file_get_contents(path).unwrap_or_default();
                if body.len() < 2 * BOUNDARY_LENGTH
                    || body[body.len() - BOUNDARY_LENGTH..] != body[..BOUNDARY_LENGTH]
                {
                    return Ok(None);
                }
                content = Some(PhpString::from(body));
            }
        }

        let bag_headers: Vec<(Vec<u8>, HeaderValues)> = headers
            .iter()
            .map(|(name, values)| {
                let name = name
                    .to_value()
                    .to_php_string()
                    .unwrap_or_default()
                    .as_bytes()
                    .to_vec();
                let values = match values {
                    Value::Array(list) => {
                        HeaderValues::Many(list.iter().map(|(_, v)| v.to_php_string()).collect())
                    }
                    other => HeaderValues::One(other.to_php_string()),
                };
                (name, values)
            })
            .collect();
        let bag = ResponseHeaderBag::new(bag_headers).map_err(foundation)?;
        let response = Response::new(content, status, bag).map_err(foundation)?;
        Ok(Some(Handle::new(response)))
    }

    fn release(file: &File) {
        let _ = file.unlock();
    }
}

impl StoreInterface for Store {
    fn is_keyed_by_body(&self) -> bool {
        true
    }

    fn cleanup(&self) -> Result<(), Throwable> {
        // unlock everything
        let locks = std::mem::take(&mut self.state().locks);
        for lock in locks.values() {
            Self::release(lock);
        }
        Ok(())
    }

    fn lock(&self, request: &RequestHandle) -> Result<Lock, Throwable> {
        let key = self.get_cache_key(request)?;
        if self.state().locks.contains_key(key.as_bytes()) {
            return Ok(Lock::Acquired);
        }
        let path = self.get_lock_path(key.as_bytes());
        let dir = php2rs_compatibility_tools::value::path::dirname(path.as_bytes());
        if !fs::is_dir(&dir) && !fsphp::mkdir_recursive(&dir, 0o777).value && !fs::is_dir(&dir) {
            return Ok(Lock::Held(path));
        }
        let opened =
            php2rs_compatibility_tools::value::path::to_path(path.as_bytes()).and_then(|p| {
                std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create(true)
                    .truncate(false)
                    .open(p)
                    .ok()
            });
        let Some(file) = opened else {
            return Ok(Lock::Held(path));
        };
        if file.try_lock().is_err() {
            return Ok(Lock::Held(path));
        }
        self.state().locks.insert(key.as_bytes().to_vec(), file);
        Ok(Lock::Acquired)
    }

    fn unlock(&self, request: &RequestHandle) -> Result<bool, Throwable> {
        let key = self.get_cache_key(request)?;
        let lock = self.state().locks.remove(key.as_bytes());
        Ok(match lock {
            Some(lock) => {
                Self::release(&lock);
                true
            }
            None => false,
        })
    }

    fn is_locked(&self, request: &RequestHandle) -> Result<bool, Throwable> {
        let key = self.get_cache_key(request)?;
        if self.state().locks.contains_key(key.as_bytes()) {
            return Ok(true); // shortcut if lock held by this process
        }
        let path = self.get_lock_path(key.as_bytes());
        if !fs::is_file(path.as_bytes()) {
            return Ok(false);
        }
        let Some(file) = php2rs_compatibility_tools::value::path::to_path(path.as_bytes())
            .and_then(|p| File::open(p).ok())
        else {
            return Ok(false);
        };
        let would_block = file.try_lock().is_err();
        Self::release(&file); // release the lock we just acquired
        Ok(would_block)
    }

    fn lookup(&self, request: &RequestHandle) -> Result<Option<ResponseHandle>, Throwable> {
        let key = self.get_cache_key(request)?;
        let entries = self.entries(key.as_bytes());
        if entries.is_empty() {
            return Ok(None);
        }

        // find a cached entry that matches the request.
        let env = request.with(|r| {
            headers_array(
                r.headers()
                    .all()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone())),
            )
        });
        let matched = entries.into_iter().find(|(stored, headers)| {
            let vary = match headers.get(&Key::from("vary")) {
                Some(Value::Array(list)) if !list.is_empty() => {
                    let values: Vec<Option<PhpString>> =
                        list.iter().map(|(_, v)| v.to_php_string()).collect();
                    implode(&values)
                }
                _ => Vec::new(),
            };
            Self::requests_match(&vary, &env, stored)
        });
        let Some((_, headers)) = matched else {
            return Ok(None);
        };

        let digest = first(&headers, "x-content-digest")
            .and_then(|v| v.to_php_string())
            .unwrap_or_default();
        let path = self.get_path(digest.as_bytes());
        if fs::file_exists(path.as_bytes()) {
            return Self::restore_response(headers, Some(path.as_bytes()));
        }

        // TODO the metaStore referenced an entity that doesn't exist in
        // the entityStore. We definitely want to return nil but we should
        // also purge the entry from the meta-store when this is detected.
        Ok(None)
    }

    fn write(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
    ) -> Result<PhpString, Throwable> {
        let key = self.get_cache_key(request)?;

        // A response that varies on "*" never matches another request, so no entry is written
        if response.with(|r| r.get_vary().iter().any(|name| name.as_bytes() == b"*")) {
            return Ok(key);
        }

        let stored_env = request.with(|r| {
            headers_array(
                r.headers()
                    .all()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone())),
            )
        });

        let has_body_file = response.with(|r| r.headers().has("X-Body-File"));
        if has_body_file {
            // Assume the response came from disk, but at least perform some safeguard checks
            let (digest, body_file) = response.with(|r| {
                (
                    r.headers().has("X-Content-Digest").then(|| {
                        r.headers()
                            .get("X-Content-Digest", None)
                            .unwrap_or_default()
                    }),
                    r.headers().get("X-Body-File", None),
                )
            });
            let Some(digest) = digest else {
                return Err(runtime(
                    "A restored response must have the X-Content-Digest header.",
                ));
            };
            if Some(self.get_path(digest.as_bytes())) != body_file {
                return Err(runtime("X-Body-File and X-Content-Digest do not match."));
            }
            // Everything seems ok, omit writing content to disk
        } else {
            // Responses that cannot provide their content, like BinaryFileResponse or
            // StreamedResponse, have no entity to store, so no entry is written
            let Some(content) = response.with(|r| r.get_content().cloned()) else {
                return Ok(key);
            };

            let digest = Self::generate_content_digest(content.as_bytes());
            response
                .with_mut(|r| {
                    r.headers_mut()
                        .set(b"X-Content-Digest", digest.clone(), true)
                })
                .map_err(foundation)?;

            if !self.save(digest.as_bytes(), content.as_bytes(), false) {
                return Err(runtime("Unable to store the entity."));
            }

            let chunked = response.with(|r| r.headers().has("Transfer-Encoding"));
            if !chunked {
                response
                    .with_mut(|r| {
                        r.headers_mut().set(
                            b"Content-Length",
                            content.len().to_string().as_str(),
                            true,
                        )
                    })
                    .map_err(foundation)?;
            }
        }

        // read existing cache entries, remove non-varying, and add this one to the list
        let vary = response.with(|r| implode(&r.headers().all_of("vary")));
        let mut entries: Vec<Entry> = self
            .entries(key.as_bytes())
            .into_iter()
            .filter(|(env, _)| !Self::requests_match(&vary, env, &stored_env))
            .collect();

        let mut headers = response.with(Self::persist_response);
        headers.remove(&Key::from("age"));

        for h in &self.private_headers {
            headers.remove(&Key::from_bytes(&h.as_bytes().to_ascii_lowercase()));
        }

        entries.insert(0, (stored_env, headers));

        if !self.save(
            key.as_bytes(),
            Self::serialize_entries(&entries).as_bytes(),
            true,
        ) {
            return Err(runtime("Unable to store the metadata."));
        }

        Ok(key)
    }

    fn invalidate(&self, request: &RequestHandle) -> Result<(), Throwable> {
        let mut modified = false;
        let key = self.get_cache_key(request)?;

        let mut entries = Vec::new();
        for (env, headers) in self.entries(key.as_bytes()) {
            let Some(response) = Self::restore_response(headers.clone(), None)? else {
                entries.push((env, headers));
                continue;
            };
            let fresh = response.with(Response::is_fresh).map_err(foundation)?;
            if fresh {
                response.with_mut(expire).map_err(foundation)?;
                modified = true;
                entries.push((env, response.with(Self::persist_response)));
            } else {
                entries.push((env, headers));
            }
        }

        if modified
            && !self.save(
                key.as_bytes(),
                Self::serialize_entries(&entries).as_bytes(),
                true,
            )
        {
            return Err(runtime("Unable to store the metadata."));
        }
        Ok(())
    }

    fn purge(&self, url: &[u8]) -> Result<bool, Throwable> {
        let mut http = url.to_vec();
        if http.starts_with(b"https:") {
            http.splice(..6, b"http:".iter().copied());
        }
        let mut https = url.to_vec();
        if https.starts_with(b"http:") {
            https.splice(..5, b"https:".iter().copied());
        }

        let purged_http = self.do_purge(&http)?;
        let purged_https = self.do_purge(&https)?;

        Ok(purged_http || purged_https)
    }
}

impl Store {
    /// `clear()`: removes all the entries of the store and releases the
    /// locks it holds.
    ///
    /// # Errors
    ///
    /// None today: `cleanup()` of the interface can fail.
    pub fn clear(&self) -> Result<(), Throwable> {
        self.cleanup()?;
        self.state().key_cache.drain();

        if let Some(root) = php2rs_compatibility_tools::value::path::to_path(self.root.as_bytes()) {
            clear_directory(&root);
        }
        Ok(())
    }

    /// `doPurge($url)`.
    fn do_purge(&self, url: &[u8]) -> Result<bool, Throwable> {
        let request = Request::create(url).map_err(foundation)?;
        let key = request_key(request)?;
        let lock = self.state().locks.remove(key.as_bytes());
        if let Some(lock) = lock {
            Self::release(&lock);
        }

        let path = self.get_path(key.as_bytes());
        if fs::is_file(path.as_bytes()) {
            fsphp::unlink(path.as_bytes());
            return Ok(true);
        }
        Ok(false)
    }
}

/// Removes what a directory holds, children first; what cannot be removed
/// stays (`@rmdir()`, `@unlink()`).
fn clear_directory(directory: &std::path::Path) {
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        // A link to a directory is a file that rmdir() refuses.
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            clear_directory(&path);
            let _ = std::fs::remove_dir(&path);
        } else if !path.is_dir() {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// `getCacheKey(Request::create($url))`: a request no one else holds,
/// so not kept in the key cache.
fn request_key(mut request: Request) -> Result<PhpString, Throwable> {
    Store::generate_cache_key(&mut request)
}
