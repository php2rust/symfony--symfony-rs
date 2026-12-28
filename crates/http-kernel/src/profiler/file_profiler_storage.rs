//! Port of Symfony\Component\HttpKernel\Profiler\FileProfilerStorage.php:
//! profiles as gzipped `serialize()` files under `<folder>/<xy>/<zw>/`, and
//! an `index.csv` of their request data read backwards by `find()`.
//!
//! The collectors a profile stores are PHP objects in the file: a
//! collector class is registered with
//! [`FileProfilerStorage::with_collector_class`] so that `read()` can make
//! it again from its `__serialize()` data; another class is an
//! `__PHP_Incomplete_Class`, which `Profile::addCollector()` refuses with
//! PHP's `\TypeError` (without its "called in" file and line). The gzip
//! bytes are flate2's, not PHP's zlib's (`gzdecode()` reads both).
//! `purge()` ignores what it cannot remove, where PHP warns.
//!
//! Upstream: symfony/http-kernel Profiler/FileProfilerStorage.php

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, clock, numeric, path};

use super::collector::{Collector, ProfiledCollector, collector};
use super::csv::{fputcsv, str_getcsv};
use super::profile::{Profile, ProfileRef};
use super::profiler_storage_interface::{Find, ProfilerStorageInterface};
use crate::exception::{PhpClass, PhpException, Throwable};

/// Makes a collector again from its `__serialize()` data.
pub type CollectorFactory = Arc<dyn Fn(&PhpArray) -> Box<dyn ProfiledCollector> + Send + Sync>;

/// `FileProfilerStorage`.
pub struct FileProfilerStorage {
    folder: Vec<u8>,
    collector_classes: HashMap<String, CollectorFactory>,
}

impl std::fmt::Debug for FileProfilerStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileProfilerStorage")
            .field("folder", &PhpString::from(self.folder.clone()))
            .field("collector_classes", &self.collector_classes.keys())
            .finish()
    }
}

/// The class this storage reports, `FileProfilerStorage::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpKernel\\Profiler\\FileProfilerStorage";

const DATA_COLLECTOR_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\DataCollector\\DataCollectorInterface";

fn runtime(message: String) -> Throwable {
    PhpException::new(PhpClass::RuntimeException, message).throwable()
}

fn io_error(error: &io::Error) -> Throwable {
    runtime(error.to_string())
}

fn system_path(bytes: &[u8]) -> Result<PathBuf, Throwable> {
    path::to_path(bytes).ok_or_else(|| {
        runtime(format!(
            "Invalid path \"{}\".",
            String::from_utf8_lossy(bytes)
        ))
    })
}

/// `is_dir($dir) || @mkdir($dir, 0777, true) || is_dir($dir)`.
fn make_dir(dir: &Path) -> bool {
    dir.is_dir() || fs::create_dir_all(dir).is_ok() || dir.is_dir()
}

/// PHP's truthiness of a string: not `''` and not `'0'`.
fn truthy(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes != b"0"
}

/// `str_contains($haystack, $needle)`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

/// `preg_match('/^[a-zA-Z0-9_-]++$/D', $token)`.
fn is_valid_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `substr($token, -$from, 2)`.
fn tail(token: &str, from: usize) -> &str {
    let start = token.len().saturating_sub(from);
    let end = (start + 2).min(token.len());
    &token[start..end]
}

/// `(int) file_get_contents($file.'.offset')` when the file exists, else 0.
fn read_offset(index: &[u8]) -> Result<i64, Throwable> {
    let mut file = index.to_vec();
    file.extend_from_slice(b".offset");
    let file = system_path(&file)?;
    if !file.is_file() {
        return Ok(0);
    }
    let bytes = fs::read(file).map_err(|e| io_error(&e))?;
    Ok(numeric::string_to_int(&bytes))
}

fn string(bytes: impl Into<Vec<u8>>) -> Value {
    Value::String(PhpString::from(bytes.into()))
}

fn optional_string(bytes: Option<PhpString>) -> Value {
    bytes.map_or(Value::Null, Value::String)
}

/// PHP's `\TypeError` for a `Profile` setter given a value of another type.
fn type_error(method: &str, parameter: &str, expected: &str, given: &Value) -> Throwable {
    PhpException::new(
        PhpClass::TypeError,
        format!(
            "Symfony\\Component\\HttpKernel\\Profiler\\Profile::{method}(): Argument #1 (${parameter}) must be of type {expected}, {} given",
            given.debug_type()
        ),
    )
    .throwable()
}

/// A `string` (or `?string`) argument in PHP's coercive mode.
fn string_argument(
    value: &Value,
    method: &str,
    parameter: &str,
    nullable: bool,
) -> Result<Option<PhpString>, Throwable> {
    match value {
        Value::Null if nullable => Ok(None),
        Value::String(s) => Ok(Some(s.clone())),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => Ok(value.to_php_string()),
        _ => Err(type_error(
            method,
            parameter,
            if nullable { "?string" } else { "string" },
            value,
        )),
    }
}

/// An `int` argument in PHP's coercive mode.
fn int_argument(value: &Value, method: &str, parameter: &str) -> Result<i64, Throwable> {
    match value {
        Value::Int(i) => Ok(*i),
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::String(s) if numeric::is_numeric(s.as_bytes()) => {
            Ok(numeric::string_to_int(s.as_bytes()))
        }
        _ => Err(type_error(method, parameter, "int", value)),
    }
}

impl FileProfilerStorage {
    /// `new FileProfilerStorage($dsn)`, `$dsn` being `file:<folder>`.
    ///
    /// # Errors
    ///
    /// The `\RuntimeException` for another DSN or a folder that cannot be
    /// created.
    pub fn new(dsn: &str) -> Result<Self, Throwable> {
        let Some(folder) = dsn.strip_prefix("file:") else {
            return Err(runtime(format!(
                "Please check your configuration. You are trying to use FileStorage with an invalid dsn \"{dsn}\". The expected format is \"file:/path/to/the/storage/folder\"."
            )));
        };
        if !make_dir(&system_path(folder.as_bytes())?) {
            return Err(runtime(format!(
                "Unable to create the storage directory ({folder})."
            )));
        }
        Ok(Self {
            folder: folder.as_bytes().to_vec(),
            collector_classes: HashMap::new(),
        })
    }

    /// Lets `read()` make collectors of `class` again.
    #[must_use]
    pub fn with_collector_class(mut self, class: &str, factory: CollectorFactory) -> Self {
        self.collector_classes
            .insert(class.to_ascii_lowercase(), factory);
        self
    }

    /// `getFilename($token)`: `<folder>/<last 2>/<2 before>/<token>`.
    ///
    /// # Errors
    ///
    /// The `\InvalidArgumentException` for a token that is not a file name.
    pub fn get_filename(&self, token: &str) -> Result<Vec<u8>, Throwable> {
        if !is_valid_token(token) {
            return Err(PhpException::new(
                PhpClass::InvalidArgumentException,
                format!(
                    "The profiler token \"{token}\" is invalid: only letters, digits, dashes and underscores are allowed."
                ),
            )
            .throwable());
        }
        let mut file = self.folder.clone();
        for part in [tail(token, 2), tail(token, 4), token] {
            file.push(b'/');
            file.extend_from_slice(part.as_bytes());
        }
        Ok(file)
    }

    /// `getIndexFilename()`.
    pub fn get_index_filename(&self) -> Vec<u8> {
        let mut file = self.folder.clone();
        file.extend_from_slice(b"/index.csv");
        file
    }

    /// `readLineFromFile($file)`: the line that ends at the file's
    /// position, read backwards and without its line end; empty lines are
    /// skipped. The position moves to that line's `\n` (or the start).
    ///
    /// # Errors
    ///
    /// What reading the file failed with.
    pub fn read_line_from_file<F: Read + Seek>(file: &mut F) -> io::Result<Option<Vec<u8>>> {
        let mut line = Vec::new();
        let mut position = file.stream_position()?;
        if 0 == position {
            return Ok(None);
        }
        loop {
            let chunk_size = position.min(1024);
            position -= chunk_size;
            file.seek(SeekFrom::Start(position))?;
            if 0 == chunk_size {
                break;
            }
            let mut buffer = vec![0; usize::try_from(chunk_size).unwrap_or(1024)];
            file.read_exact(&mut buffer)?;
            let Some(up_to) = buffer.iter().rposition(|&b| b == b'\n') else {
                buffer.extend_from_slice(&line);
                line = buffer;
                continue;
            };
            position += up_to as u64;
            let mut found = buffer[up_to + 1..].to_vec();
            found.extend_from_slice(&line);
            line = found;
            file.seek(SeekFrom::Start(position))?;
            if !line.is_empty() {
                break;
            }
        }
        Ok(if line.is_empty() { None } else { Some(line) })
    }

    /// `createProfileFromData($token, $data, $parent)`.
    fn create_profile_from_data(
        &self,
        token: &str,
        data: &PhpArray,
        parent: Option<ProfileRef>,
    ) -> Result<ProfileRef, Throwable> {
        let field = |name: &str| data.get(&Key::from(name)).cloned().unwrap_or(Value::Null);
        let profile = Profile::new(token);
        profile.set_ip(string_argument(&field("ip"), "setIp", "ip", true)?);
        let method = string_argument(&field("method"), "setMethod", "method", false)?;
        profile.set_method(method.unwrap_or_default());
        profile.set_url(string_argument(&field("url"), "setUrl", "url", true)?);
        profile.set_time(int_argument(&field("time"), "setTime", "time")?);
        profile.set_status_code(int_argument(
            &field("status_code"),
            "setStatusCode",
            "statusCode",
        )?);
        let virtual_type = field("virtual_type");
        let virtual_type = if virtual_type.is_truthy() {
            virtual_type
        } else {
            string("request")
        };
        profile.set_virtual_type(string_argument(
            &virtual_type,
            "setVirtualType",
            "virtualType",
            true,
        )?);
        let has_errors = data
            .get(&Key::from("has_errors"))
            .filter(|v| !matches!(v, Value::Null))
            .is_some_and(Value::is_truthy);
        profile.set_has_errors(has_errors);
        let has_dump = data
            .get(&Key::from("has_dump"))
            .is_some_and(Value::is_truthy);
        profile.set_has_dump(has_dump);
        profile.set_collectors(self.collectors(&field("data"))?);

        let mut parent = parent;
        if parent.is_none()
            && let Value::String(token) = field("parent")
            && truthy(token.as_bytes())
        {
            parent = self.read(&String::from_utf8_lossy(token.as_bytes()))?;
        }
        if let Some(parent) = parent {
            profile.set_parent(parent);
        }

        if let Value::Array(children) = field("children") {
            for token in children.values() {
                let Value::String(token) = token else {
                    continue;
                };
                let token = String::from_utf8_lossy(token.as_bytes()).into_owned();
                if let Some(child) = self.do_read(&token, Some(Arc::clone(&profile)))? {
                    profile.add_child(&child);
                }
            }
        }
        Ok(profile)
    }

    /// The collectors of `$data['data']`, made again by their classes.
    fn collectors(&self, data: &Value) -> Result<Vec<Collector>, Throwable> {
        let Value::Array(data) = data else {
            return Ok(Vec::new());
        };
        data.values()
            .map(|value| {
                let factory = value.as_object().and_then(|object| {
                    self.collector_classes
                        .get(&object.class().to_ascii_lowercase())
                        .map(|factory| factory(&object.properties()))
                });
                factory.map(collector).ok_or_else(|| {
                    PhpException::new(
                        PhpClass::TypeError,
                        format!(
                            "Symfony\\Component\\HttpKernel\\Profiler\\Profile::addCollector(): Argument #1 ($collector) must be of type {DATA_COLLECTOR_INTERFACE}, {} given",
                            value.as_object().map_or_else(
                                || value.debug_type(),
                                |_| "__PHP_Incomplete_Class".to_owned()
                            )
                        ),
                    )
                    .throwable()
                })
            })
            .collect()
    }

    /// `doRead($token, $profile)`.
    fn do_read(
        &self,
        token: &str,
        profile: Option<ProfileRef>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        if !truthy(token.as_bytes()) || !is_valid_token(token) {
            return Ok(None);
        }
        let file = system_path(&self.get_filename(token)?)?;
        if !file.exists() {
            return Ok(None);
        }
        let Ok(mut handle) = File::open(&file) else {
            return Ok(None);
        };
        let mut data = Vec::new();
        let read = handle
            .lock_shared()
            .and_then(|()| handle.read_to_end(&mut data));
        handle.unlock().map_err(|e| io_error(&e))?;
        read.map_err(|e| io_error(&e))?;

        let mut decoded = Vec::new();
        if GzDecoder::new(data.as_slice())
            .read_to_end(&mut decoded)
            .is_ok()
            && !decoded.is_empty()
        {
            data = decoded;
        }

        let mut classes = Classes::new();
        for class in self.collector_classes.keys() {
            classes.allow(class);
        }
        let registry = Registry::default();
        let value = Unserializer::new(&classes, &registry)
            .unserialize(&data)
            .map_err(|thrown| runtime(thrown.message.to_string()))?;
        match value {
            Some(Value::Array(data)) if !data.is_empty() => {
                Ok(Some(self.create_profile_from_data(token, &data, profile)?))
            }
            _ => Ok(None),
        }
    }

    /// `removeExpiredProfiles()` (private upstream; its tests call it by
    /// reflection): the profiles indexed more than two days ago are
    /// removed, and `index.csv.offset` says where the index rows still in
    /// use start.
    ///
    /// # Errors
    ///
    /// The index or its offset file could not be read or written.
    pub fn remove_expired_profiles(&self) -> Result<(), Throwable> {
        let minimal_profile_timestamp = clock::time() - 2 * 86400;
        let file = self.get_index_filename();
        let index = fs::read(system_path(&file)?).map_err(|e| io_error(&e))?;

        let mut offset = read_offset(&file)?;
        if 0 != offset && offset > i64::try_from(index.len()).unwrap_or(i64::MAX) {
            // the index was recreated after the offset was saved
            offset = 0;
        }
        let mut position = usize::try_from(offset).unwrap_or(0);

        while position < index.len() {
            let rest = &index[position..];
            let length = rest
                .iter()
                .position(|&b| b == b'\n')
                .map_or(rest.len(), |i| i + 1);
            let line = &rest[..length];
            position += length;
            if b"0" == line {
                break;
            }
            let length = i64::try_from(length).unwrap_or(i64::MAX);
            let values = str_getcsv(line);

            if 7 > values.len() {
                // skip invalid lines
                offset += length;
                continue;
            }

            let token = values[0].clone().unwrap_or_default();
            let time = values[4].clone().unwrap_or_default();
            if numeric::string_to_int(&time) >= minimal_profile_timestamp {
                break;
            }

            let token = String::from_utf8_lossy(&token);
            if is_valid_token(&token) {
                let _ = fs::remove_file(system_path(&self.get_filename(&token)?)?);
            }
            offset += length;
        }

        let mut offset_file = file;
        offset_file.extend_from_slice(b".offset");
        fs::write(system_path(&offset_file)?, offset.to_string()).map_err(|e| io_error(&e))
    }

    /// The row `find()` returns for one index line.
    fn row(values: Vec<Option<Vec<u8>>>) -> PhpArray {
        let mut values = values.into_iter();
        let mut next = || values.next().flatten();
        let token = next().unwrap_or_default();
        let ip = next().unwrap_or_default();
        let method = next().unwrap_or_default();
        let url = next().unwrap_or_default();
        let time = numeric::string_to_int(&next().unwrap_or_default());
        let parent = next().unwrap_or_default();
        let status_code = next().unwrap_or_default();
        let virtual_type = next();
        let has_errors = next();
        let has_dump = next();

        let mut profile = PhpArray::new();
        profile.insert("token", string(token));
        profile.insert("ip", string(ip));
        profile.insert("method", string(method));
        profile.insert("url", string(url));
        profile.insert("time", Value::Int(time));
        profile.insert("parent", string(parent));
        profile.insert("status_code", string(status_code));
        profile.insert(
            "virtual_type",
            string(
                virtual_type
                    .filter(|t| truthy(t))
                    .unwrap_or_else(|| b"request".to_vec()),
            ),
        );
        profile.insert(
            "has_errors",
            Value::Bool(has_errors.is_some_and(|e| truthy(&e))),
        );
        profile.insert(
            "has_dump",
            Value::Bool(has_dump.is_some_and(|e| truthy(&e))),
        );
        profile
    }

    /// Whether an index line passes the criteria (before the filter).
    fn matches(criteria: &Find<'_>, values: &[Option<Vec<u8>>]) -> bool {
        let value = |i: usize| values.get(i).cloned().flatten().unwrap_or_default();
        let url = value(3);
        let url_filter = criteria.url.filter(|u| truthy(u)).is_some_and(|filter| {
            filter
                .strip_prefix(b"!")
                .map_or_else(|| !contains(&url, filter), |rest| contains(&url, rest))
        });
        let ip_filter = criteria
            .ip
            .is_some_and(|ip| truthy(ip) && !contains(&value(1), ip));
        let method_filter = criteria
            .method
            .is_some_and(|method| truthy(method) && !contains(&value(2), method));
        let status_filter = criteria
            .status_code
            .is_some_and(|code| !code.is_empty() && !contains(&value(6), code));
        if ip_filter || url_filter || method_filter || status_filter {
            return false;
        }
        let time = numeric::string_to_int(&value(4));
        if criteria
            .start
            .is_some_and(|start| 0 != start && time < start)
        {
            return false;
        }
        !criteria.end.is_some_and(|end| 0 != end && time > end)
    }

    /// The array `write()` serializes.
    fn profile_data(profile: &ProfileRef) -> PhpArray {
        let profile_token = profile.get_token();
        // when there are errors in sub-requests, the parent and/or children tokens
        // may equal the profile token, resulting in infinite loops
        let parent_token = profile
            .get_parent_token()
            .filter(|parent| *parent != profile_token);
        let mut children_token = PhpArray::new();
        for (i, child) in profile.get_children().iter().enumerate() {
            let token = child.get_token();
            if token != profile_token && truthy(token.as_bytes()) {
                children_token.insert(
                    Key::from(i64::try_from(i).unwrap_or(i64::MAX)),
                    string(token),
                );
            }
        }
        let mut collectors = PhpArray::new();
        for (name, collector) in profile.get_collectors() {
            let collector = collector
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let object = GenericObject::new(collector.class(), collector.serialize());
            collectors.insert(name.as_str(), Value::Object(new_object(object)));
        }

        // Store profile
        let mut data = PhpArray::new();
        data.insert("token", string(profile_token.as_str()));
        data.insert("parent", parent_token.map_or(Value::Null, string));
        data.insert("children", Value::Array(children_token));
        data.insert("data", Value::Array(collectors));
        data.insert("ip", optional_string(profile.get_ip()));
        data.insert("method", optional_string(profile.get_method()));
        data.insert("url", optional_string(profile.get_url()));
        data.insert("time", Value::Int(profile.get_time()));
        data.insert(
            "status_code",
            profile.get_status_code().map_or(Value::Null, Value::Int),
        );
        let virtual_type = profile
            .get_virtual_type()
            .unwrap_or_else(|| PhpString::from("request"));
        data.insert("virtual_type", Value::String(virtual_type));
        data.insert("has_errors", Value::Bool(profile.has_errors()));
        data.insert("has_dump", Value::Bool(profile.has_dump()));

        data
    }

    /// The `index.csv` line of a new profile.
    fn index_line(profile: &ProfileRef) -> Vec<u8> {
        let bytes = |s: Option<PhpString>| s.map_or_else(Vec::new, |s| s.as_bytes().to_vec());
        let time = match profile.get_time() {
            0 => clock::time(),
            time => time,
        };
        fputcsv(&[
            profile.get_token().into_bytes(),
            bytes(profile.get_ip()),
            bytes(profile.get_method()),
            bytes(profile.get_url()),
            time.to_string().into_bytes(),
            profile.get_parent_token().unwrap_or_default().into_bytes(),
            profile
                .get_status_code()
                .map_or_else(Vec::new, |c| c.to_string().into_bytes()),
            bytes(Some(
                profile
                    .get_virtual_type()
                    .unwrap_or_else(|| PhpString::from("request")),
            )),
            if profile.has_errors() {
                b"1".to_vec()
            } else {
                b"0".to_vec()
            },
            if profile.has_dump() {
                b"1".to_vec()
            } else {
                b"0".to_vec()
            },
        ])
    }

    fn try_find(&self, criteria: &Find<'_>) -> io::Result<Vec<PhpArray>> {
        let file = self.get_index_filename();
        let Some(path) = path::to_path(&file).filter(|p| p.exists()) else {
            return Ok(Vec::new());
        };

        // the lines before this offset belong to expired profiles, whose files were already removed
        let mut offset = read_offset(&file).unwrap_or(0);

        let mut handle = File::open(path)?;
        let end = handle.seek(SeekFrom::End(0))?;
        let end = i64::try_from(end).unwrap_or(i64::MAX);
        if end < offset {
            // the index was recreated after the offset was saved
            offset = 0;
        }

        let mut result: Vec<(Vec<u8>, PhpArray)> = Vec::new();
        let limit = criteria.limit;
        loop {
            let count = i64::try_from(result.len()).unwrap_or(i64::MAX);
            if limit.is_none_or(|limit| count >= limit) {
                break;
            }
            let position = i64::try_from(handle.stream_position()?).unwrap_or(i64::MAX);
            if position <= offset {
                break;
            }
            let Some(line) = Self::read_line_from_file(&mut handle)? else {
                break;
            };
            if b"0" == line.as_slice() {
                break;
            }
            let values = str_getcsv(&line);

            if 7 > values.len() {
                // skip invalid lines
                continue;
            }
            if !Self::matches(criteria, &values) {
                continue;
            }
            let token = values[0].clone().unwrap_or_default();
            let profile = Self::row(values);
            if let Some(filter) = criteria.filter
                && !filter(&profile)
            {
                continue;
            }
            if let Some(slot) = result.iter_mut().find(|(t, _)| *t == token) {
                slot.1 = profile;
            } else {
                result.push((token, profile));
            }
        }
        Ok(result.into_iter().map(|(_, profile)| profile).collect())
    }
}

impl ProfilerStorageInterface for FileProfilerStorage {
    fn class(&self) -> &str {
        CLASS
    }

    fn find(&self, criteria: &Find<'_>) -> Result<Vec<PhpArray>, Throwable> {
        self.try_find(criteria).map_err(|e| io_error(&e))
    }

    /// `purge()`: every file and directory under the folder is removed.
    fn purge(&self) {
        fn remove_children(dir: &Path) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    remove_children(&path);
                    let _ = fs::remove_dir(&path);
                } else {
                    let _ = fs::remove_file(&path);
                }
            }
        }
        if let Some(folder) = path::to_path(&self.folder) {
            remove_children(&folder);
        }
    }

    fn read(&self, token: &str) -> Result<Option<ProfileRef>, Throwable> {
        self.do_read(token, None)
    }

    fn write(&self, profile: &ProfileRef) -> Result<bool, Throwable> {
        let file = self.get_filename(&profile.get_token())?;
        let file_path = system_path(&file)?;

        let profile_indexed = file_path.is_file();
        if !profile_indexed {
            // Create directory
            let dir = path::dirname(&file);
            if !make_dir(&system_path(&dir)?) {
                return Err(runtime(format!(
                    "Unable to create the storage directory ({}).",
                    String::from_utf8_lossy(&dir)
                )));
            }
        }

        let data = Self::profile_data(profile);
        let data = serialize(&Value::Array(data));
        let mut encoder = GzEncoder::new(Vec::new(), Compression::new(1));
        let data = encoder
            .write_all(data.as_bytes())
            .and_then(|()| encoder.finish())
            .map_err(|e| io_error(&e))?;

        let written = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&file_path)
            .and_then(|mut handle| {
                handle.lock()?;
                handle.set_len(0)?;
                handle.write_all(&data)?;
                handle.unlock()
            });
        if written.is_err() {
            return Ok(false);
        }

        if !profile_indexed {
            // Add to index
            let Ok(mut index) = OpenOptions::new()
                .append(true)
                .create(true)
                .open(system_path(&self.get_index_filename())?)
            else {
                return Ok(false);
            };
            let line = Self::index_line(profile);
            if index.write_all(&line).is_err() {
                return Ok(false);
            }
            drop(index);

            if 1 == random_int_1_to_10() {
                self.remove_expired_profiles()?;
            }
        }

        Ok(true)
    }
}

/// `random_int(1, 10)` from the OS's random source; 10 when it fails.
fn random_int_1_to_10() -> u8 {
    let mut byte = [0u8; 1];
    loop {
        if getrandom::fill(&mut byte).is_err() {
            return 10;
        }
        // Rejection keeps every value equally likely.
        if byte[0] < 250 {
            return byte[0] % 10 + 1;
        }
    }
}
