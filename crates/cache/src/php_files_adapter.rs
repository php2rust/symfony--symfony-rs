//! Port of Symfony\Component\Cache\Adapter\PhpFilesAdapter.php, with
//! `Traits/FilesystemCommonTrait.php` (the hashed directory tree, atomic
//! writes, `doClear()`/`doDelete()`): one PHP file per item, which returns
//! its expiry and its value.
//!
//! PHP `include`s the files, so `OPcache` keeps them in memory. Here a file
//! is read as data with symfony-var-exporter's `php_file::Parser`: the
//! three shapes `doSave()` writes (`return [$expiry, $value];`, the same
//! with the value in a `CachedValueInterface` class in append-only mode,
//! and `return $getExpiry ? $expiry : $value;` under the
//! `Symfony\Component\VarExporter\Internal` namespace), where a value is
//! data or a metadata wrapper (`\deepclone_from_array(...)` of the
//! `ValueWrapper`, or of a value with objects). A file that is missing,
//! or that is not in one of these shapes, is a miss, as a file that fails
//! to `include` is upstream. An object of a class symfony-var-exporter
//! cannot describe (`deep_clone::register_class`) is a value it cannot
//! export, so its save fails ("non-serializable"), as upstream's does for
//! a closure. `isSupported()` is false (there is no `OPcache`), so
//! `doSave()` never compiles a file.
//!
//! `self::$valuesCache` (append-only mode) and `self::$startTime` are
//! process-wide.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/PhpFilesAdapter.php Traits/FilesystemCommonTrait.php Traits/CachedValueInterface.php

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};

use php_value::{PhpArray, Value};
use psr_cache::Throwable;
use symfony_filesystem::php as fs;
use symfony_finder::fs as finder;
use symfony_var_exporter::php_file::Parser;

use crate::PruneableInterface;
use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::exception::Exception;
use crate::filesystem_common::{FilesystemCommon, shown};
use crate::value_wrapper::{Packed, ValueWrapper};

/// `PhpFilesAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\PhpFilesAdapter";

/// `\Symfony\Component\Cache\Traits\CachedValueInterface::class`, as the
/// generated files name it.
const CACHED_VALUE_INTERFACE: &[u8] = b"\\Symfony\\Component\\Cache\\Traits\\CachedValueInterface";

/// The namespace of the files that hold a value `$getExpiry` guards.
const INTERNAL_NAMESPACE: &[u8] = b"Symfony\\Component\\VarExporter\\Internal";

/// `PhpFilesAdapter`: an [`AbstractAdapter`] over PHP files.
pub type PhpFilesAdapter = AbstractAdapter<PhpFiles>;

/// The expiry a file holds: a time, or `PHP_INT_MAX`.
type Expiry = i64;

/// A value as a file holds it.
#[derive(Debug, Clone, PartialEq)]
enum Stored {
    /// A literal or an array of the `return [$expiry, $value];` shape,
    /// where the string `'N;'` stands for `null`.
    Static(Value),
    /// What `getValue()` or the namespaced file returns, as it is.
    Exact(Packed),
}

impl Stored {
    /// The value `doFetch()` gives.
    fn fetched(self) -> Packed {
        match self {
            Self::Static(Value::String(s)) if s.as_bytes() == b"N;" => Packed::Value(Value::Null),
            Self::Static(value) => Packed::Value(value),
            Self::Exact(packed) => packed,
        }
    }
}

/// What `include $file` gives: the expiry, and the value.
#[derive(Debug, Clone)]
struct Entry {
    expires_at: Expiry,
    value: Stored,
}

/// `self::$valuesCache`: the entries read in append-only mode, by file.
static VALUES_CACHE: LazyLock<Mutex<HashMap<Vec<u8>, Entry>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// `self::$startTime`: `$_SERVER['REQUEST_TIME'] ?? time()`, the first
/// time a `PhpFilesAdapter` is made.
static START_TIME: OnceLock<i64> = OnceLock::new();

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn values_cache() -> MutexGuard<'static, HashMap<Vec<u8>, Entry>> {
    lock(&VALUES_CACHE)
}

/// The storage of a [`PhpFilesAdapter`].
#[derive(Debug)]
pub struct PhpFiles {
    /// `FilesystemCommonTrait`'s state.
    common: FilesystemCommon,
    append_only: bool,
    /// `$this->values` (kept in append-only mode).
    values: Mutex<HashMap<Vec<u8>, Packed>>,
    /// `$this->files`.
    files: Mutex<HashMap<Vec<u8>, Vec<u8>>>,
}

impl AbstractAdapter<PhpFiles> {
    /// `new PhpFilesAdapter($namespace, $defaultLifetime, $directory,
    /// $appendOnly)`. Errs when the namespace holds a character other
    /// than `[-+_.A-Za-z0-9]`.
    pub fn create(
        namespace: &[u8],
        default_lifetime: i64,
        directory: Option<&[u8]>,
        append_only: bool,
    ) -> Result<Self, Throwable> {
        START_TIME.get_or_init(php_value::clock::time);
        let backend = PhpFiles::init(namespace, directory.unwrap_or_default(), append_only)?;
        Self::new(backend, b"", default_lifetime)
    }

    /// `PhpFilesAdapter::isSupported()`: false, as there is no `OPcache`.
    pub const fn is_supported() -> bool {
        false
    }
}

impl PhpFiles {
    /// `init($namespace, $directory)` (`FilesystemCommonTrait`).
    fn init(namespace: &[u8], directory: &[u8], append_only: bool) -> Result<Self, Throwable> {
        Ok(Self {
            common: FilesystemCommon::init(CLASS, namespace, directory)?,
            append_only,
            values: Mutex::new(HashMap::new()),
            files: Mutex::new(HashMap::new()),
        })
    }

    /// The directory the files are in (with a trailing `/`).
    pub fn directory(&self) -> &[u8] {
        self.common.directory()
    }

    /// `getFile($id, $mkdir)`: the file of an id, in a two-level directory
    /// named after its hash (created when `mkdir`).
    pub fn get_file(&self, id: &[u8], mkdir: bool) -> Vec<u8> {
        self.common.get_file(id, mkdir)
    }

    fn file_of(&self, id: &[u8]) -> Vec<u8> {
        lock(&self.files)
            .entry(id.to_vec())
            .or_insert_with(|| self.get_file(id, false))
            .clone()
    }

    /// `include $file`: the entry, or `None` when the file is missing or
    /// not in a shape `doSave()` writes.
    fn include(file: &[u8]) -> Option<Entry> {
        let source = fs::file_get_contents(file).ok()?;
        read_entry(&source)
    }

    /// `self::$valuesCache[$file]`, else `include $file` (kept in
    /// `self::$valuesCache` in append-only mode).
    fn entry(&self, file: &[u8]) -> Option<Entry> {
        let cached = values_cache().get(file).cloned();
        if cached.is_some() {
            return cached;
        }
        let entry = Self::include(file)?;
        if self.append_only {
            values_cache().insert(file.to_vec(), entry.clone());
        }
        Some(entry)
    }

    /// `getFileKey($file)`: the key the first line of the file names.
    fn get_file_key(file: &[u8]) -> Vec<u8> {
        let Ok(source) = fs::file_get_contents(file) else {
            return Vec::new();
        };
        let line_end = source
            .iter()
            .position(|&c| c == b'\n')
            .map_or(source.len(), |i| i + 1);
        let line = &source[..line_end];
        let encoded = line.get(8..).unwrap_or_default();
        let end = encoded
            .iter()
            .rposition(|c| !b" \t\n\r\0\x0B".contains(c))
            .map_or(0, |i| i + 1);
        php_value::url::rawurldecode(&encoded[..end])
    }

    /// `doUnlink($file)`.
    fn do_unlink(file: &[u8]) -> bool {
        values_cache().remove(file);
        fs::unlink(file)
    }

    /// The code `doSave()` writes for a value, and whether it is static.
    fn dump(key: &[u8], value: &Packed) -> Result<(Vec<u8>, bool), Throwable> {
        let non_serializable = || {
            Exception::invalid_argument(format!(
                "Cache key \"{}\" has non-serializable \"{}\" value.",
                shown(key),
                value.debug_type()
            ))
        };
        let value = match value {
            Packed::Wrapped(wrapper) => {
                return Ok((wrapper.export().map_err(|_| non_serializable())?, false));
            }
            Packed::Value(value) => value,
        };
        Ok(match value {
            Value::Null => (b"'N;'".to_vec(), true),
            Value::Object(_) | Value::Array(_) => {
                symfony_var_exporter::VarExporter::export_static(value)
                    .map_err(|_| non_serializable())?
            }
            // Wrap "N;" in a closure to not confuse it with an encoded `null`
            Value::String(s) => (var_export_string(s.as_bytes()), s.as_bytes() != b"N;"),
            Value::Resource(_) => return Err(non_serializable()),
            Value::Int(i) => (i.to_string().into_bytes(), true),
            Value::Float(f) => (php_value::numeric::var_export_float(*f).into_bytes(), true),
            Value::Bool(true) => (b"true".to_vec(), true),
            Value::Bool(false) => (b"false".to_vec(), true),
        })
    }
}

/// `var_export($string, true)`: single-quoted, `'` and `\` escaped, and
/// each NUL byte as `' . "\0" . '`.
fn var_export_string(value: &[u8]) -> Vec<u8> {
    let mut out = vec![b'\''];
    for &c in value {
        match c {
            b'\'' | b'\\' => out.extend_from_slice(&[b'\\', c]),
            0 => out.extend_from_slice(b"' . \"\\0\" . '"),
            c => out.push(c),
        }
    }
    out.push(b'\'');
    out
}

/// Reads a file `doSave()` wrote.
fn read_entry(source: &[u8]) -> Option<Entry> {
    let mut parser = Parser::new(source);
    parser.open_tag().ok()?;
    parser.skip_trivia();
    let namespaced = if parser.keyword(b"namespace") {
        parser.skip_trivia();
        if !parser.eat_bytes(INTERNAL_NAMESPACE) {
            return None;
        }
        parser.skip_trivia();
        if !parser.eat(b';') {
            return None;
        }
        parser.skip_trivia();
        true
    } else {
        false
    };
    if !parser.keyword(b"return") {
        return None;
    }
    parser.skip_trivia();
    let entry = if namespaced {
        if !parser.eat_bytes(b"$getExpiry") {
            return None;
        }
        parser.skip_trivia();
        if !parser.eat(b'?') {
            return None;
        }
        let expires_at = expiry(&mut parser)?;
        parser.skip_trivia();
        if !parser.eat(b':') {
            return None;
        }
        Entry {
            expires_at,
            value: Stored::Exact(value(&mut parser)?),
        }
    } else {
        if !parser.eat(b'[') {
            return None;
        }
        let expires_at = expiry(&mut parser)?;
        parser.skip_trivia();
        if !parser.eat(b',') {
            return None;
        }
        parser.skip_trivia();
        let value = if parser.keyword(b"new") {
            Stored::Exact(cached_value(&mut parser)?)
        } else {
            match value(&mut parser)? {
                Packed::Value(value) => Stored::Static(value),
                wrapped @ Packed::Wrapped(_) => Stored::Exact(wrapped),
            }
        };
        parser.skip_trivia();
        if !parser.eat(b']') {
            return None;
        }
        Entry { expires_at, value }
    };
    parser.skip_trivia();
    if !parser.eat(b';') {
        return None;
    }
    parser.skip_trivia();
    parser.at_end().then_some(entry)
}

/// An expiry: an integer or `PHP_INT_MAX`.
fn expiry(parser: &mut Parser<'_>) -> Option<Expiry> {
    parser.skip_trivia();
    if parser.keyword(b"PHP_INT_MAX") {
        return Some(i64::MAX);
    }
    match parser.expression().ok()? {
        Value::Int(i) => Some(i),
        _ => None,
    }
}

/// A value: data, or `\deepclone_from_array([...], null, true)` of a
/// metadata wrapper or of a value with objects.
fn value(parser: &mut Parser<'_>) -> Option<Packed> {
    if let Some(packed) = ValueWrapper::read_call(parser) {
        return packed.ok();
    }
    parser.expression().ok().map(Packed::Value)
}

/// The rest of `new class() implements \...\CachedValueInterface {
/// public function getValue(): mixed { return <value>; } }`: the value.
fn cached_value(parser: &mut Parser<'_>) -> Option<Packed> {
    let words: [&[u8]; 5] = [b"class", b"(", b")", b"implements", CACHED_VALUE_INTERFACE];
    let body: [&[u8]; 9] = [
        b"{",
        b"public",
        b"function",
        b"getValue",
        b"(",
        b")",
        b":",
        b"mixed",
        b"{",
    ];
    for word in words.iter().chain(body.iter()) {
        parser.skip_trivia();
        if !parser.eat_bytes(word) {
            return None;
        }
    }
    parser.skip_trivia();
    if !parser.keyword(b"return") {
        return None;
    }
    let value = value(parser)?;
    for word in [b";", b"}", b"}"] {
        parser.skip_trivia();
        if !parser.eat_bytes(word) {
            return None;
        }
    }
    Some(value)
}

impl Backend for PhpFiles {
    const CLASS: &'static str = CLASS;

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let now = if self.append_only {
            0
        } else {
            php_value::clock::time()
        };
        let mut values = Vec::new();
        let mut missing_ids = Vec::new();
        if self.append_only {
            let memo = lock(&self.values);
            for id in ids {
                match memo.get(id) {
                    Some(value) => values.push((id.clone(), value.clone())),
                    None => missing_ids.push(id.clone()),
                }
            }
        } else {
            missing_ids = ids.to_vec();
        }
        for id in missing_ids {
            let file = self.file_of(&id);
            let Some(entry) = self.entry(&file) else {
                continue;
            };
            if now >= entry.expires_at {
                lock(&self.values).remove(&id);
                values_cache().remove(&file);
                continue;
            }
            let value = entry.value.fetched();
            if self.append_only {
                lock(&self.values).insert(id.clone(), value.clone());
            }
            values.push((id, value));
        }
        Ok(values)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        if self.append_only && lock(&self.values).contains_key(id) {
            return Ok(true);
        }
        let file = self.file_of(id);
        let Some(entry) = self.entry(&file) else {
            return Ok(false);
        };
        let now = if self.append_only {
            lock(&self.values).insert(id.to_vec(), entry.value.fetched());
            0
        } else {
            php_value::clock::time()
        };
        Ok(now < entry.expires_at)
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        lock(&self.values).clear();
        Ok(self
            .common
            .do_clear(namespace, Self::get_file_key, Self::do_unlink))
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        {
            let mut memo = lock(&self.values);
            for id in ids {
                memo.remove(id);
            }
        }
        Ok(self.common.do_delete(ids, Self::do_unlink))
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let mut ok = true;
        let expiry = if lifetime == 0 {
            b"PHP_INT_MAX".to_vec()
        } else {
            (php_value::clock::time() + lifetime)
                .to_string()
                .into_bytes()
        };
        let start_time = *START_TIME.get_or_init(php_value::clock::time);

        for (key, value) in values {
            lock(&self.values).remove(key);
            let (value, is_static_value) = Self::dump(key, value)?;
            let encoded_key = php_value::url::rawurlencode(key);

            let mut code = Vec::new();
            if is_static_value {
                code.extend_from_slice(b"return [");
                code.extend_from_slice(&expiry);
                code.extend_from_slice(b", ");
                code.extend_from_slice(&value);
                code.extend_from_slice(b"];");
            } else if self.append_only {
                code.extend_from_slice(b"return [");
                code.extend_from_slice(&expiry);
                code.extend_from_slice(b", new class() implements ");
                code.extend_from_slice(CACHED_VALUE_INTERFACE);
                code.extend_from_slice(b" { public function getValue(): mixed { return ");
                code.extend_from_slice(&value);
                code.extend_from_slice(b"; } }];");
            } else {
                // upstream drops the namespace from the exported code
                // (str_replace('\Symfony\Component\VarExporter\Internal\\', '', $value))
                let value = remove_all(&value, b"\\Symfony\\Component\\VarExporter\\Internal\\");
                code.extend_from_slice(b"namespace ");
                code.extend_from_slice(INTERNAL_NAMESPACE);
                code.extend_from_slice(b";\n\nreturn $getExpiry ? ");
                code.extend_from_slice(&expiry);
                code.extend_from_slice(b" : ");
                code.extend_from_slice(&value);
                code.push(b';');
            }

            let file = self.get_file(key, true);
            lock(&self.files).insert(key.clone(), file.clone());
            let mut data = b"<?php //".to_vec();
            data.extend_from_slice(&encoded_key);
            data.extend_from_slice(b"\n\n");
            data.extend_from_slice(&code);
            data.push(b'\n');
            // Since OPcache only compiles files older than the script
            // execution start, set the file's mtime in the past
            ok = self.common.write(&file, &data, Some(start_time - 10))? && ok;
            values_cache().remove(&file);
        }

        if !ok && let Some(e) = self.common.not_writable() {
            return Err(e);
        }
        Ok(ok)
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn duplicate(&self) -> Self {
        Self {
            common: self.common.duplicate(),
            append_only: self.append_only,
            values: Mutex::new(lock(&self.values).clone()),
            files: Mutex::new(lock(&self.files).clone()),
        }
    }
}

/// `str_replace($search, '', $subject)`.
fn remove_all(subject: &[u8], search: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut at = 0;
    while at < subject.len() {
        if subject[at..].starts_with(search) {
            at += search.len();
        } else {
            out.push(subject[at]);
            at += 1;
        }
    }
    out
}

impl PruneableInterface for PhpFiles {
    /// `prune()`: deletes the files that expired (and those that cannot
    /// be read).
    fn prune(&self) -> bool {
        let time = php_value::clock::time();
        let mut pruned = true;
        for file in self.common.scan_hash_dir() {
            let expires_at = Self::include(&file).map_or(time, |entry| entry.expires_at);
            if time >= expires_at {
                pruned = (Self::do_unlink(&file) || !finder::file_exists(&file)) && pruned;
            }
        }
        pruned
    }
}

/// The interfaces and parent classes of `PhpFilesAdapter`.
pub const PHP_FILES_ADAPTER_TYPES: &[&str] = &[
    CLASS,
    crate::abstract_adapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
];

/// A `PhpFilesAdapter` as a PHP object (a container service): `clear()`,
/// `prune()`, `reset()`, `commit()`, `hasItem()`, `deleteItem()`,
/// `deleteItems()` and `enableVersioning()` can be called by name.
#[derive(Debug, Clone)]
pub struct PhpFilesAdapterObject(pub Arc<PhpFilesAdapter>);

impl php_value::PhpObject for PhpFilesAdapterObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        PHP_FILES_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "clear",
            "commit",
            "deleteItem",
            "deleteItems",
            "enableVersioning",
            "hasItem",
            "prune",
            "reset",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php_value::value::Thrown>> {
        use psr_cache::CacheItemPoolInterface as _;

        use crate::ResettableInterface as _;

        let string = |i: usize| -> Vec<u8> {
            arguments
                .get(i)
                .and_then(Value::to_php_string)
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
        };
        let thrown = |e: Throwable| {
            let (class, message) = Exception::of(&*e).map_or_else(
                || ("Exception".to_owned(), e.to_string()),
                |e| (e.class().to_owned(), e.message.clone()),
            );
            php_value::value::Thrown::new(class, message, 0)
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "clear" => Ok(Value::Bool(self.0.clear_with_prefix(&string(0)))),
            "commit" => Ok(Value::Bool(self.0.commit())),
            "prune" => Ok(Value::Bool(self.0.prune())),
            "reset" => {
                self.0.reset();
                Ok(Value::Null)
            }
            "enableversioning" => Ok(Value::Bool(
                self.0
                    .enable_versioning(arguments.first().is_none_or(Value::is_truthy)),
            )),
            "hasitem" => self.0.has_item(&string(0)).map(Value::Bool).map_err(thrown),
            "deleteitem" => self
                .0
                .delete_item(&string(0))
                .map(Value::Bool)
                .map_err(thrown),
            "deleteitems" => {
                let keys: Vec<Vec<u8>> = match arguments.first() {
                    Some(Value::Array(keys)) => keys
                        .values()
                        .map(|k| k.to_php_string().unwrap_or_default().as_bytes().to_vec())
                        .collect(),
                    _ => Vec::new(),
                };
                let keys: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
                self.0.delete_items(&keys).map(Value::Bool).map_err(thrown)
            }
            _ => return None,
        })
    }
}
