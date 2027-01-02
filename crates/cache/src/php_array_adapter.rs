//! Port of Symfony\Component\Cache\Adapter\PhpArrayAdapter.php: values
//! cached at warm-up time in a PHP file that returns two arrays (the keys'
//! ids and the deduplicated values), read-only, with a fallback pool for
//! the other keys.
//!
//! PHP `include`s the file. Here the file is read as data with
//! symfony-var-exporter's `php_file`: the shape `warmUp()` writes
//! (`return [[keys], [values]];`, with `'N;'` strings and values with
//! objects, `\deepclone_from_array(...)`, in a `CachedValueInterface`
//! class), else any file that returns literals and arrays. Other PHP code
//! is refused with a `CacheException` that gives its line and column. An
//! object of a class symfony-var-exporter cannot describe is refused as
//! upstream refuses values it cannot export ("non-serializable"); the
//! list of classes to preload it returns is always empty
//! (`$foundClasses` is not ported).
//!
//! `create()` takes an [`AdapterInterface`]: the `ProxyAdapter` that
//! upstream wraps other PSR-6 pools in is not ported. The file is a PHP
//! path (bytes); `self::$valuesCache` is a process-wide map from the path
//! to the values read.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/PhpArrayAdapter.php

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, request_objects};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Throwable};
use symfony_cache_contracts::{CacheInterface, Callback};
use symfony_filesystem::php as fs;
use symfony_finder::fs as finder;
use symfony_var_exporter::VarExporter;
use symfony_var_exporter::php_file::{self, Parser, Returned, Unsupported};

use crate::adapter::{AdapterInterface, forward_reset};
use crate::cache_item::CacheItem;
use crate::exception::{Exception, Kind};
use crate::value_wrapper::fresh;
use crate::{PruneableInterface, ResettableInterface, contracts_trait};

/// `\Symfony\Component\Cache\Traits\CachedValueInterface::class`, as the
/// generated file names it.
const CACHED_VALUE_INTERFACE: &[u8] = b"\\Symfony\\Component\\Cache\\Traits\\CachedValueInterface";

/// A value of the file's second array.
#[derive(Debug, Clone, PartialEq)]
enum Stored {
    /// A literal or an array.
    Static(Value),
    /// `new class() implements CachedValueInterface { ... return <value>; }`:
    /// what `getValue()` returns.
    Cached(Value),
}

/// The two arrays the file returns: `$this->keys` and `$this->values`.
#[derive(Debug, Default)]
struct Values {
    keys: PhpArray,
    values: HashMap<Key, Stored>,
}

impl Values {
    /// `$this->values[$this->keys[$key]]`, if `isset($this->keys[$key])`.
    fn lookup(&self, key: &[u8]) -> Option<Value> {
        let id = match self.keys.get(&Key::from_bytes(key)) {
            None | Some(Value::Null) => return None,
            Some(id) => id_key(id),
        };
        // an id with no value is PHP's "Undefined array key" warning and null
        let value = match id.and_then(|id| self.values.get(&id)) {
            None => Value::Null,
            // 'N;' === $value: null
            Some(Stored::Static(Value::String(s))) if s.as_bytes() == b"N;" => Value::Null,
            Some(Stored::Static(value)) => value.clone(),
            // `getValue()` runs each time, and makes new objects each time
            Some(Stored::Cached(value)) => fresh(value),
        };
        Some(value)
    }

    fn has(&self, key: &[u8]) -> bool {
        !matches!(
            self.keys.get(&Key::from_bytes(key)),
            None | Some(Value::Null)
        )
    }
}

/// The array key PHP makes of an id.
fn id_key(id: &Value) -> Option<Key> {
    match id {
        Value::Int(i) => Some(Key::Int(*i)),
        Value::String(s) => Some(Key::from_bytes(s.as_bytes())),
        Value::Bool(b) => Some(Key::Int(i64::from(*b))),
        #[expect(clippy::cast_possible_truncation, reason = "PHP truncates a float key")]
        Value::Float(f) => Some(Key::Int(*f as i64)),
        Value::Null | Value::Array(_) | Value::Object(_) | Value::Resource(_) => None,
    }
}

/// `self::$valuesCache`: the values read, by file.
static VALUES_CACHE: LazyLock<Mutex<HashMap<Vec<u8>, Arc<Values>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn values_cache() -> MutexGuard<'static, HashMap<Vec<u8>, Arc<Values>>> {
    VALUES_CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `Symfony\Component\Cache\Adapter\PhpArrayAdapter`.
#[derive(Debug)]
pub struct PhpArrayAdapter<P> {
    file: Vec<u8>,
    pool: P,
    /// `$this->keys` and `$this->values`; `None` until `initialize()`.
    state: Mutex<Option<Arc<Values>>>,
    /// `$this->computing` of `ContractsTrait`.
    computing: Mutex<HashSet<Vec<u8>>>,
}

impl<P: AdapterInterface> PhpArrayAdapter<P> {
    /// `PhpArrayAdapter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter";

    /// `new PhpArrayAdapter($file, $fallbackPool)`.
    pub fn new(file: impl Into<Vec<u8>>, fallback_pool: P) -> Self {
        Self {
            file: file.into(),
            pool: fallback_pool,
            state: Mutex::new(None),
            computing: Mutex::default(),
        }
    }

    /// `PhpArrayAdapter::create($file, $fallbackPool)`.
    pub fn create(file: impl Into<Vec<u8>>, fallback_pool: P) -> Self {
        Self::new(file, fallback_pool)
    }

    /// The fallback pool.
    pub const fn pool(&self) -> &P {
        &self.pool
    }

    fn state(&self) -> MutexGuard<'_, Option<Arc<Values>>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `$this->values`, after `initialize()` if they are not set.
    fn values(&self) -> Result<Arc<Values>, Throwable> {
        let mut state = self.state();
        if let Some(values) = &*state {
            return Ok(Arc::clone(values));
        }
        let values = self.load()?;
        *state = Some(Arc::clone(&values));
        Ok(values)
    }

    /// `initialize()`: loads the cache file.
    fn initialize(&self) -> Result<(), Throwable> {
        let values = self.load()?;
        *self.state() = Some(values);
        Ok(())
    }

    fn load(&self) -> Result<Arc<Values>, Throwable> {
        if let Some(values) = values_cache().get(&self.file) {
            return Ok(Arc::clone(values));
        }
        if !finder::is_file(&self.file) {
            return Ok(Arc::new(Values::default()));
        }
        let source = fs::file_get_contents(&self.file)
            .map_err(|warning| Exception::new(Kind::Cache, warning).thrown())?;
        let values = Arc::new(request_objects::permanent(|| self.read(&source))?);
        values_cache().insert(self.file.clone(), Arc::clone(&values));
        Ok(values)
    }

    /// `(include $this->file) ?: [[], []]`, and the check that it holds
    /// the two arrays.
    fn read(&self, source: &[u8]) -> Result<Values, Throwable> {
        if let Some(values) = generated(source) {
            return Ok(values);
        }
        let returned = php_file::evaluate(source).map_err(|e| self.unsupported(&e))?;
        let value = match returned {
            Returned::Value(value) => value,
            // include gives 1
            Returned::Nothing => Value::Int(1),
        };
        let value = if value.is_truthy() {
            value
        } else {
            return Ok(Values::default());
        };
        let Value::Array(array) = value else {
            return Err(Exception::new(
                Kind::Cache,
                format!(
                    "count(): Argument #1 ($value) must be of type Countable|array, {} given",
                    value.debug_type()
                ),
            )
            .thrown());
        };
        // 2 !== count($values) || !isset($values[0], $values[1])
        let (Some(Value::Array(keys)), Some(Value::Array(values))) =
            (array.get(&Key::Int(0)), array.get(&Key::Int(1)))
        else {
            return Ok(Values::default());
        };
        if array.len() != 2 {
            return Ok(Values::default());
        }
        Ok(Values {
            keys: keys.clone(),
            values: values
                .iter()
                .map(|(k, v)| (k.clone(), Stored::Static(v.clone())))
                .collect(),
        })
    }

    fn unsupported(&self, error: &Unsupported) -> Throwable {
        Exception::new(
            Kind::Cache,
            format!(
                "Cannot read the cache file \"{}\" (line {}, column {}): {}.",
                String::from_utf8_lossy(&self.file),
                error.line,
                error.column,
                error.message
            ),
        )
        .thrown()
    }

    /// `$createCacheItem($key, $value, $isHit)`.
    fn create_cache_item(key: &[u8], value: Value, is_hit: bool) -> CacheItem {
        CacheItem {
            key: key.to_vec(),
            value,
            is_hit,
            ..CacheItem::default()
        }
    }

    /// `warmUp()`'s checks that the file, or its directory (created if
    /// missing), can be written.
    fn check_writable(&self) -> Result<(), Throwable> {
        let shown = |path: &[u8]| String::from_utf8_lossy(path).into_owned();
        if finder::file_exists(&self.file) {
            if !finder::is_file(&self.file) {
                return Err(Exception::invalid_argument(format!(
                    "Cache path exists and is not a file: \"{}\".",
                    shown(&self.file)
                )));
            }
            if !fs::is_writable(&self.file) {
                return Err(Exception::invalid_argument(format!(
                    "Cache file is not writable: \"{}\".",
                    shown(&self.file)
                )));
            }
        } else {
            let directory = php2rs_compatibility_tools::value::path::dirname(&self.file);
            if !finder::is_dir(&directory)
                && !fs::mkdir_recursive(&directory, 0o777).value
                && !finder::is_dir(&directory)
            {
                return Err(Exception::invalid_argument(format!(
                    "Cache directory does not exist and cannot be created: \"{}\".",
                    shown(&directory)
                )));
            }
            if !fs::is_writable(&directory) {
                return Err(Exception::invalid_argument(format!(
                    "Cache directory is not writable: \"{}\".",
                    shown(&directory)
                )));
            }
        }
        Ok(())
    }

    /// `warmUp($values)`: writes the values to the file, then reads it.
    /// Returns the classes to preload: none (`$foundClasses` is not
    /// ported).
    pub fn warm_up(&self, values: &PhpArray) -> Result<Vec<String>, Throwable> {
        self.check_writable()?;

        let mut dumped_values: Vec<u8> = Vec::new();
        let mut dumped_map: HashMap<u128, usize> = HashMap::new();
        let mut dump: Vec<u8> = b"<?php\n\n// This file has been auto-generated by the Symfony Cache Component.\n\nreturn [[\n\n".to_vec();

        for (key, value) in values.iter() {
            let key_text = match key {
                Key::Int(i) => i.to_string().into_bytes(),
                Key::Str(s) => s.as_bytes().to_vec(),
            };
            CacheItem::validate_key_bytes(&key_text)?;
            let (code, is_static_value) = dump_value(&key_text, value)?;
            let mut code = code;
            if !is_static_value {
                let mut wrapped = b"new class() implements ".to_vec();
                wrapped.extend_from_slice(CACHED_VALUE_INTERFACE);
                wrapped.extend_from_slice(b" { public function getValue(): mixed { return ");
                wrapped.extend_from_slice(&code);
                wrapped.extend_from_slice(b"; } }");
                code = wrapped;
            }
            let hash = twox_hash::XxHash3_128::oneshot(&code);
            let id = if let Some(&id) = dumped_map.get(&hash) {
                id
            } else {
                let id = dumped_map.len();
                dumped_map.insert(hash, id);
                dumped_values.extend_from_slice(format!("{id} => ").as_bytes());
                dumped_values.extend_from_slice(&code);
                dumped_values.extend_from_slice(b",\n");
                id
            };
            match key {
                Key::Int(i) => dump.extend_from_slice(i.to_string().as_bytes()),
                Key::Str(s) => dump.extend_from_slice(&var_export_string(s.as_bytes())),
            }
            dump.extend_from_slice(format!(" => {id},\n").as_bytes());
        }

        dump.extend_from_slice(b"\n], [\n\n");
        dump.extend_from_slice(&dumped_values);
        dump.extend_from_slice(b"\n]];\n");

        let directory = php2rs_compatibility_tools::value::path::dirname(&self.file);
        // the warnings are silenced with @
        let Some(tmp_file) = fs::tempnam(
            &directory,
            php2rs_compatibility_tools::value::path::basename(&self.file),
        )
        .value
        else {
            return Err(Exception::cache(format!(
                "Failed to create a temporary file for \"{}\".",
                String::from_utf8_lossy(&self.file)
            )));
        };

        let written = fs::file_put_contents(&tmp_file, &dump);
        let _ = fs::chmod(&tmp_file, 0o666 & !fs::umask());
        if written.value != Some(dump.len()) || !fs::rename(&tmp_file, &self.file).value {
            let _ = fs::unlink(&tmp_file);

            return Err(Exception::cache(format!(
                "Failed to write cache file \"{}\".",
                String::from_utf8_lossy(&self.file)
            )));
        }
        values_cache().remove(&self.file);

        self.initialize()?;

        Ok(Vec::new())
    }
}

/// The code `warmUp()` writes for a value, and whether it is static
/// (else it goes in the `CachedValueInterface` class).
fn dump_value(key_text: &[u8], value: &Value) -> Result<(Vec<u8>, bool), Throwable> {
    let non_serializable = || {
        Exception::invalid_argument(format!(
            "Cache key \"{}\" has non-serializable \"{}\" value.",
            String::from_utf8_lossy(key_text),
            value.debug_type()
        ))
    };
    let mut is_static_value = true;
    let code = match value {
        Value::Null => b"'N;'".to_vec(),
        Value::Object(_) | Value::Array(_) => {
            let (code, is_static) =
                VarExporter::export_static(value).map_err(|_| non_serializable())?;
            is_static_value = is_static;
            code
        }
        Value::String(s) => {
            // Wrap "N;" in a closure to not confuse it with an encoded `null`
            if s.as_bytes() == b"N;" {
                is_static_value = false;
            }
            var_export_string(s.as_bytes())
        }
        Value::Resource(_) => return Err(non_serializable()),
        Value::Int(i) => i.to_string().into_bytes(),
        Value::Float(f) => {
            php2rs_compatibility_tools::value::numeric::var_export_float(*f).into_bytes()
        }
        Value::Bool(b) => {
            if *b {
                b"true".to_vec()
            } else {
                b"false".to_vec()
            }
        }
    };
    Ok((code, is_static_value))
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

/// The file in the shape `warmUp()` writes: `return [[keys], [values]];`
/// where a value can be the `CachedValueInterface` class. `None` for any
/// other file.
fn generated(source: &[u8]) -> Option<Values> {
    let mut parser = Parser::new(source);
    parser.open_tag().ok()?;
    parser.skip_trivia();
    if !parser.keyword(b"return") {
        return None;
    }
    parser.skip_trivia();
    if !parser.eat(b'[') {
        return None;
    }
    let Value::Array(keys) = parser.expression().ok()? else {
        return None;
    };
    parser.skip_trivia();
    if !parser.eat(b',') {
        return None;
    }
    parser.skip_trivia();
    if !parser.eat(b'[') {
        return None;
    }
    let mut values = HashMap::new();
    loop {
        parser.skip_trivia();
        if parser.eat(b']') {
            break;
        }
        let id = id_key(&parser.expression().ok()?)?;
        parser.skip_trivia();
        if !parser.eat_bytes(b"=>") {
            return None;
        }
        parser.skip_trivia();
        let value = if parser.keyword(b"new") {
            Stored::Cached(cached_value(&mut parser)?)
        } else {
            Stored::Static(parser.expression().ok()?)
        };
        values.insert(id, value);
        parser.skip_trivia();
        if parser.eat(b',') {
            continue;
        }
        parser.skip_trivia();
        if parser.eat(b']') {
            break;
        }
        return None;
    }
    parser.skip_trivia();
    let _ = parser.eat(b',');
    parser.skip_trivia();
    if !parser.eat(b']') {
        return None;
    }
    parser.skip_trivia();
    if !parser.eat(b';') {
        return None;
    }
    parser.skip_trivia();
    let _ = parser.closing_tag();
    parser.skip_trivia();
    parser.at_end().then_some(Values { keys, values })
}

/// The rest of `new class() implements \...\CachedValueInterface {
/// public function getValue(): mixed { return <value>; } }`: the value.
fn cached_value(parser: &mut Parser<'_>) -> Option<Value> {
    let words: [&[u8]; 4] = [b"class", b"(", b")", b"implements"];
    for word in words {
        parser.skip_trivia();
        if !parser.eat_bytes(word) {
            return None;
        }
    }
    parser.skip_trivia();
    if !parser.eat_bytes(CACHED_VALUE_INTERFACE) {
        return None;
    }
    let words: [&[u8]; 9] = [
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
    for word in words {
        parser.skip_trivia();
        if !parser.eat_bytes(word) {
            return None;
        }
    }
    parser.skip_trivia();
    if !parser.keyword(b"return") {
        return None;
    }
    let value = match crate::value_wrapper::ValueWrapper::read_call(parser) {
        Some(Ok(crate::value_wrapper::Packed::Value(value))) => value,
        Some(_) => return None,
        None => parser.expression().ok()?,
    };
    for word in [b";", b"}", b"}"] {
        parser.skip_trivia();
        if !parser.eat_bytes(word) {
            return None;
        }
    }
    Some(value)
}

impl<P: AdapterInterface> CacheItemPoolInterface for PhpArrayAdapter<P> {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        let values = self.values()?;
        match values.lookup(key) {
            Some(value) => Ok(Self::create_cache_item(key, value, true)),
            None => self.pool.get_item(key),
        }
    }

    /// `getItems()`: the stored items in order, then the fallback pool's.
    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        let values = self.values()?;
        let mut items = Vec::with_capacity(keys.len());
        let mut fallback_keys = Vec::new();
        for &key in keys {
            match values.lookup(key) {
                Some(value) => items.push(Self::create_cache_item(key, value, true)),
                None => fallback_keys.push(key),
            }
        }
        if !fallback_keys.is_empty() {
            items.extend(self.pool.get_items(&fallback_keys)?);
        }
        Ok(items)
    }

    fn has_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        let values = self.values()?;
        Ok(values.has(key) || self.pool.has_item(key)?)
    }

    fn clear(&self) -> bool {
        self.clear_prefix(b"")
    }

    fn delete_item(&self, key: &[u8]) -> Result<bool, Throwable> {
        let values = self.values()?;
        Ok(!values.has(key) && self.pool.delete_item(key)?)
    }

    fn delete_items(&self, keys: &[&[u8]]) -> Result<bool, Throwable> {
        let values = self.values()?;
        let mut deleted = true;
        let mut fallback_keys = Vec::new();
        for &key in keys {
            if values.has(key) {
                deleted = false;
            } else {
                fallback_keys.push(key);
            }
        }
        if !fallback_keys.is_empty() {
            deleted = self.pool.delete_items(&fallback_keys)? && deleted;
        }
        Ok(deleted)
    }

    /// `save()`: false for a stored key (or a file that cannot be read).
    fn save(&self, item: &CacheItem) -> bool {
        self.values()
            .is_ok_and(|values| !values.has(item.get_key()) && self.pool.save(item))
    }

    /// `saveDeferred()`: false for a stored key (or a file that cannot be
    /// read).
    fn save_deferred(&self, item: &CacheItem) -> bool {
        self.values()
            .is_ok_and(|values| !values.has(item.get_key()) && self.pool.save_deferred(item))
    }

    fn commit(&self) -> bool {
        self.pool.commit()
    }
}

impl<P: AdapterInterface> AdapterInterface for PhpArrayAdapter<P> {
    /// `clear($prefix)`: forgets the stored values, removes the file, and
    /// clears the fallback pool.
    fn clear_prefix(&self, prefix: &[u8]) -> bool {
        *self.state() = Some(Arc::new(Values::default()));
        let cleared = fs::unlink(&self.file) || !finder::file_exists(&self.file);
        values_cache().remove(&self.file);
        self.pool.clear_prefix(prefix) && cleared
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    /// `prune()` (ProxyTrait): the fallback pool's, `false` when it cannot
    /// prune.
    fn prune_pool(&self) -> Option<bool> {
        Some(self.pool.prune_pool().unwrap_or(false))
    }

    fn reset_pool(&self) {
        self.pool.reset_pool();
    }

    /// `reset($shutdown)` (`ProxyTrait`): resets the fallback pool.
    fn reset_pool_with(&self, shutdown: bool) {
        forward_reset(&self.pool, shutdown);
    }

    fn as_cache(&self) -> Option<&dyn CacheInterface<Item = CacheItem>> {
        Some(self)
    }
}

impl<P: AdapterInterface> CacheInterface for PhpArrayAdapter<P> {
    type Item = CacheItem;

    /// `get()`: a stored value, else the fallback pool's `get()`, or
    /// `doGet()` on a fallback pool that is no `CacheInterface`.
    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        let values = self.values()?;
        if let Some(value) = values.lookup(key) {
            return Ok(value);
        }
        match self.pool.as_cache() {
            Some(pool) => pool.get(key, callback, beta, metadata),
            None => contracts_trait::do_get(
                &self.pool,
                Self::CLASS,
                &self.computing,
                None,
                key,
                callback,
                beta,
                metadata,
                None,
            ),
        }
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_item(key)
    }
}

impl<P: AdapterInterface + PruneableInterface> PruneableInterface for PhpArrayAdapter<P> {
    /// `prune()` (ProxyTrait): the fallback pool's.
    fn prune(&self) -> bool {
        self.pool.prune()
    }
}

impl<P: AdapterInterface + ResettableInterface> ResettableInterface for PhpArrayAdapter<P> {
    /// `reset()` (ProxyTrait): resets the fallback pool.
    fn reset(&self) {
        self.pool.reset();
    }

    fn reset_with(&self, shutdown: bool) {
        self.reset_pool_with(shutdown);
    }
}

/// The interfaces of `PhpArrayAdapter`.
pub const PHP_ARRAY_ADAPTER_TYPES: &[&str] = &[
    "Symfony\\Component\\Cache\\Adapter\\PhpArrayAdapter",
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// A `PhpArrayAdapter` over a shared fallback pool as a PHP object (a
/// container service): `clear()`, `commit()`, `hasItem()`, `deleteItem()`,
/// `prune()` and `reset()` can be called by name.
#[derive(Debug, Clone)]
pub struct PhpArrayAdapterObject(pub Arc<PhpArrayAdapter<crate::adapter::SharedAdapter>>);

impl php2rs_compatibility_tools::value::PhpObject for PhpArrayAdapterObject {
    fn class(&self) -> &str {
        PhpArrayAdapter::<crate::adapter::SharedAdapter>::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        PHP_ARRAY_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["clear", "commit", "deleteItem", "hasItem", "prune", "reset"]
            .iter()
            .chain(&crate::object_methods::CONTRACT_METHODS)
            .map(|&method| method.to_owned())
            .collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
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
            php2rs_compatibility_tools::value::value::Thrown::new(class, message, 0)
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "clear" => Ok(Value::Bool(self.0.clear_prefix(&string(0)))),
            "commit" => Ok(Value::Bool(self.0.commit())),
            "prune" => Ok(Value::Bool(self.0.prune_pool().unwrap_or(false))),
            "reset" => {
                self.0
                    .reset_pool_with(arguments.first().is_some_and(Value::is_truthy));
                Ok(Value::Null)
            }
            "hasitem" => self.0.has_item(&string(0)).map(Value::Bool).map_err(thrown),
            "deleteitem" => self
                .0
                .delete_item(&string(0))
                .map(Value::Bool)
                .map_err(thrown),
            _ => return crate::object_methods::call_contract_method(&*self.0, name, arguments),
        })
    }
}
