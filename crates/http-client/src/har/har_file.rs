//! Port of Symfony\Component\HttpClient\Har\HarFile.php: the entries of an
//! HTTP Archive (HAR) file, read, matched, written and replayed.
//!
//! The archive is the PHP array of its JSON, so that what this class does
//! not know stays in the file. `creatorVersion()` asks Composer for the
//! installed version of symfony/http-client; there is no Composer here, so
//! it is PHP's `unknown`.
//!
//! Upstream: symfony/http-client Har/HarFile.php

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::value::json::{
    self, JSON_PRETTY_PRINT, JSON_THROW_ON_ERROR, JSON_UNESCAPED_SLASHES, JSON_UNESCAPED_UNICODE,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64};
use symfony_clock::Clock;

use crate::contracts::Response;
use crate::exception::{Exception, Kind, Result};
use crate::response::{MockBody, MockResponse};

/// `HarFile`.
#[derive(Debug, Clone)]
pub struct HarFile {
    har: Value,
    path: Option<Vec<u8>>,
}

/// `$value[$name] ?? null`.
fn get(value: &Value, name: &str) -> Value {
    match value {
        Value::Array(array) => array.get(&Key::from(name)).cloned().unwrap_or_default(),
        _ => Value::Null,
    }
}

fn array(value: Value) -> PhpArray {
    match value {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    }
}

fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_default(|s| s.as_bytes().to_vec())
}

fn length(text: &[u8]) -> Value {
    Value::Int(i64::try_from(text.len()).unwrap_or(i64::MAX))
}

fn map<const N: usize>(entries: [(&str, Value); N]) -> PhpArray {
    let mut map = PhpArray::new();
    for (name, value) in entries {
        map.insert(name, value);
    }
    map
}

/// A message with `path` between `before` and `after`.
fn about(before: &str, path: &[u8], after: &str) -> PhpString {
    PhpString::from([before.as_bytes(), path, after.as_bytes()].concat())
}

fn runtime(message: PhpString) -> Exception {
    Exception::other("RuntimeException", message)
}

fn json_exception(message: &str, code: i64) -> Exception {
    Exception::other("JsonException", message.to_owned()).with_code(code)
}

/// The path of a file, or an exception for one the system cannot name.
fn file_path(path: &[u8]) -> Result<PathBuf> {
    php2rs_compatibility_tools::value::path::to_path(path)
        .ok_or_else(|| runtime(about("Unable to write the \"", path, "\" file.")))
}

fn is_file(path: &[u8]) -> bool {
    php2rs_compatibility_tools::value::path::to_path(path).is_some_and(|path| path.is_file())
}

/// `dirname($path)`.
fn directory(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

impl HarFile {
    /// `HarFile::create()`.
    pub fn create() -> Self {
        let creator = map([
            ("name", Value::from("symfony/http-client")),
            // creatorVersion()
            ("version", Value::from("unknown")),
        ]);
        let log = map([
            ("version", Value::from("1.2")),
            ("creator", Value::Array(creator)),
            ("entries", Value::Array(PhpArray::new())),
        ]);

        Self {
            har: Value::Array(map([("log", Value::Array(log))])),
            path: None,
        }
    }

    /// `HarFile::fromFile($path)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when the file does not exist, a
    /// `\JsonException` when it does not contain valid JSON.
    pub fn from_file(path: &[u8]) -> Result<Self> {
        let Some(file) =
            php2rs_compatibility_tools::value::path::to_path(path).filter(|file| file.is_file())
        else {
            return Err(Exception::other(
                "InvalidArgumentException",
                about("Invalid file path provided: \"", path, "\"."),
            ));
        };

        // file_get_contents() gives false on a read error: json_decode('')
        let contents = fs::read(file).unwrap_or_default();
        let har = json::decode_assoc(&contents, 512, false)
            .map_err(|e| json_exception(e.message(), e.code()))?;

        Ok(Self {
            har,
            path: Some(path.to_vec()),
        })
    }

    /// `HarFile::update($path, $mutate)`: loads the file (or starts a new
    /// one), hands it to `mutate` and writes it back atomically, under a
    /// lock that keeps concurrent writers from losing entries.
    ///
    /// # Errors
    ///
    /// What reading or writing the file raises, or what `mutate` raises.
    pub fn update<T>(path: &[u8], mutate: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        lock(path, || {
            let mut har = if is_file(path) {
                Self::from_file(path)?
            } else {
                Self::create()
            };
            let result = mutate(&mut har)?;
            har.save(path)?;

            Ok(result)
        })
    }

    /// `HarFile::rewrite($path, $position, $entry)`: writes the entry
    /// recorded at the given position of a recording session, which
    /// rewrites the file; gives the index of the entry.
    ///
    /// The first position moves the previous version of the file aside. An
    /// entry that records the same exchange as the entry at the same
    /// position in that previous version is kept as it was, so that
    /// recording an unchanged API again leaves the file unchanged.
    ///
    /// # Errors
    ///
    /// What reading or writing the files raises.
    pub fn rewrite(path: &[u8], position: usize, entry: PhpArray) -> Result<usize> {
        lock(path, || {
            let previous_path = temp_path(path, "previous.har");

            if 0 == position {
                if is_file(path) {
                    // rename() copies a file to another file system
                    let from = file_path(path)?;
                    if fs::rename(&from, &previous_path).is_err()
                        && fs::copy(&from, &previous_path).is_ok()
                    {
                        let _ = fs::remove_file(&from);
                    }
                } else if previous_path.is_file() {
                    let _ = fs::remove_file(&previous_path);
                }
            }

            let previous = if previous_path.is_file() {
                Self::from_file(&php2rs_compatibility_tools::value::path::from_path(
                    &previous_path,
                ))?
                .entry(position)
            } else {
                None
            };
            let mut har = if 0 != position && is_file(path) {
                Self::from_file(path)?
            } else {
                Self::create()
            };
            let index = har.add_entry(match previous {
                Some(previous) if is_same_exchange(&previous, &entry) => previous,
                _ => entry,
            });
            har.save(path)?;

            Ok(index)
        })
    }

    fn entries(&self) -> PhpArray {
        array(get(&get(&self.har, "log"), "entries"))
    }

    /// `$this->har['log']['entries'][$index] ?? null`.
    fn entry(&self, index: usize) -> Option<PhpArray> {
        match self
            .entries()
            .get(&Key::Int(i64::try_from(index).unwrap_or(i64::MAX)))
        {
            Some(Value::Array(entry)) => Some(entry.clone()),
            _ => None,
        }
    }

    /// `findEntryIndex($method, $url, $body, $consumed, $reuseLastMatch)`.
    /// `body` is the request body to compare, or `None` when it cannot be
    /// compared, like a streamed one. `consumed` has the indexes already
    /// replayed or recorded, so that several recordings of the same request
    /// are served in order. With `reuse_last_match`, the last match is
    /// served again once all matches are consumed, instead of being a miss.
    ///
    /// # Errors
    ///
    /// A `HarEntryNotFoundException` when no entry matches, or an
    /// `\InvalidArgumentException` for a body with an unknown encoding.
    pub fn find_entry_index(
        &self,
        method: &str,
        url: &[u8],
        body: Option<&[u8]>,
        consumed: &[usize],
        reuse_last_match: bool,
    ) -> Result<usize> {
        let mut last_match = None;
        let wanted = (Value::from(method), Value::String(url.into()));

        for (index, entry) in self.entries().iter() {
            let Key::Int(index) = index else {
                continue;
            };
            let index = usize::try_from(*index).unwrap_or(usize::MAX);
            let request = get(entry, "request");
            if !wanted.0.identical(&get(&request, "method"))
                || !wanted.1.identical(&get(&request, "url"))
            {
                continue;
            }

            if let Some(body) = body
                && body != Self::decode_content(&array(get(&request, "postData")))?
            {
                continue;
            }

            if !consumed.contains(&index) {
                return Ok(index);
            }

            last_match = Some(index);
        }

        if let Some(last_match) = last_match.filter(|_| reuse_last_match) {
            return Ok(last_match);
        }

        Err(Exception::new(
            Kind::HarEntryNotFound,
            PhpString::from(
                [
                    b"File \"".as_slice(),
                    self.path.as_deref().unwrap_or(b"unknown"),
                    b"\" does not contain a response for HTTP request \"",
                    method.as_bytes(),
                    b"\" \"",
                    url,
                    b"\".",
                ]
                .concat(),
            ),
        ))
    }

    /// `createResponse($index)`.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for content with an unknown encoding.
    pub fn create_response(&self, index: usize) -> Result<Response> {
        let entry = Value::Array(self.entry(index).unwrap_or_default());
        let request = get(&entry, "request");
        let response = get(&entry, "response");

        let mut response_headers = PhpArray::new();
        for header in array(get(&response, "headers")).values() {
            let name = Key::from(get(header, "name").to_php_string().unwrap_or_default());
            let value = get(header, "value");
            if let Some(Value::Array(values)) = response_headers.get_mut(&name) {
                let _ = values.push(value);
            } else {
                response_headers.insert(name, Value::Array(PhpArray::list([value])));
            }
        }

        let info = map([
            ("http_code", get(&response, "status")),
            ("http_method", get(&request, "method")),
            ("response_headers", Value::Array(response_headers)),
            ("url", get(&request, "url")),
        ]);

        Ok(MockResponse::new(
            MockBody::from(Self::decode_content(&array(get(&response, "content")))?),
            info,
        ))
    }

    /// `HarFile::createEntry($method, $url, $requestBody, $requestHeaders,
    /// $status, $responseHeaders, $content)`: the headers are lists of
    /// values by name.
    pub fn create_entry(
        method: &str,
        url: &[u8],
        request_body: Option<&[u8]>,
        request_headers: &PhpArray,
        status: i64,
        response_headers: &PhpArray,
        content: &[u8],
    ) -> PhpArray {
        let mime_type = |headers: &PhpArray| match headers.get(&Key::from("content-type")) {
            Some(Value::Array(values)) => values.values().next().cloned().unwrap_or_default(),
            _ => Value::from(""),
        };
        let started = Clock::get()
            .now()
            .set_timezone(&DateTimeZone::utc())
            .format("Y-m-d\\TH:i:s.v\\Z");
        let http = || Value::from("HTTP/1.1");
        let empty = || Value::Array(PhpArray::new());

        let post_data = request_body.map_or(Value::Null, |body| {
            let mut data = encode_content(body);
            data.insert("mimeType", mime_type(request_headers));
            Value::Array(data)
        });
        let request = map([
            ("method", Value::from(method)),
            ("url", Value::String(url.into())),
            ("httpVersion", http()),
            ("cookies", empty()),
            ("headers", Value::Array(format_headers(request_headers))),
            ("queryString", empty()),
            ("postData", post_data),
            ("headersSize", Value::Int(-1)),
            ("bodySize", request_body.map_or(Value::Int(0), length)),
        ]);

        let mut data = encode_content(content);
        data.insert("size", length(content));
        data.insert("mimeType", mime_type(response_headers));
        let response = map([
            ("status", Value::Int(status)),
            ("statusText", Value::from("")),
            ("httpVersion", http()),
            ("cookies", empty()),
            ("headers", Value::Array(format_headers(response_headers))),
            ("content", Value::Array(data)),
            ("redirectURL", Value::from("")),
            ("headersSize", Value::Int(-1)),
            ("bodySize", length(content)),
        ]);

        let timings = map([
            ("send", Value::Int(0)),
            ("wait", Value::Int(0)),
            ("receive", Value::Int(0)),
        ]);
        map([
            ("startedDateTime", Value::from(started)),
            ("time", Value::Int(0)),
            ("request", Value::Array(request)),
            ("response", Value::Array(response)),
            ("cache", empty()),
            ("timings", Value::Array(timings)),
        ])
    }

    /// `addEntry($entry)`: appends an entry, in the order it was recorded,
    /// and gives its index.
    pub fn add_entry(&mut self, entry: PhpArray) -> usize {
        let mut har = array(std::mem::take(&mut self.har));
        let mut log = array(har.get(&Key::from("log")).cloned().unwrap_or_default());
        let mut entries = array(log.get(&Key::from("entries")).cloned().unwrap_or_default());
        let _ = entries.push(Value::Array(entry));
        let index = entries.len() - 1;
        log.insert("entries", Value::Array(entries));
        har.insert("log", Value::Array(log));
        self.har = Value::Array(har);

        index
    }

    /// `toArray()`.
    pub fn to_array(&self) -> PhpArray {
        array(self.har.clone())
    }

    /// `HarFile::decodeContent($content)`: the text, base64-decoded when so
    /// encoded.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` for another encoding.
    pub fn decode_content(content: &PhpArray) -> Result<Vec<u8>> {
        let field = |name: &str| content.get(&Key::from(name)).cloned().unwrap_or_default();
        let text = bytes(&field("text"));
        let encoding = field("encoding");
        if encoding.is_null() {
            return Ok(text);
        }

        let encoding = bytes(&encoding);
        if encoding == b"base64" {
            return Ok(base64::decode(&text));
        }

        Err(Exception::other(
            "InvalidArgumentException",
            about(
                "Unsupported encoding \"",
                &encoding,
                "\", currently only base64 is supported.",
            ),
        ))
    }

    /// `save($path)`.
    fn save(&self, path: &[u8]) -> Result<()> {
        let unwritable = || runtime(about("Unable to write the \"", path, "\" file."));
        let target = file_path(path)?;
        let mut name = target.file_name().map_or_default(std::ffi::OsStr::to_owned);
        let suffix = getrandom::u64().map_err(|_| unwritable())?;
        name.push(format!(".{suffix:016x}"));
        let tmp = directory(&target).join(name);

        // tempnam() makes the file readable by its owner only, and PHP then gives it the usual mode: a new file has it
        if let Err(_e) = File::create_new(&tmp) {
            return Err(runtime(about(
                "Unable to create a temporary file next to \"",
                path,
                "\".",
            )));
        }

        let flags = JSON_PRETTY_PRINT
            | JSON_UNESCAPED_SLASHES
            | JSON_UNESCAPED_UNICODE
            | JSON_THROW_ON_ERROR;
        let result = match json::encode(&self.har, flags, 512) {
            Ok(json::Encoded {
                json: Some(json), ..
            }) => fs::write(&tmp, json)
                .and_then(|()| fs::rename(&tmp, &target))
                .map_err(|_| unwritable()),
            Ok(json::Encoded { error, .. }) => {
                Err(error.map_or_else(unwritable, |e| json_exception(e.message(), e.code())))
            }
            Err(json::EncodeFailure::Json { error, .. }) => {
                Err(json_exception(error.message(), error.code()))
            }
            Err(json::EncodeFailure::Thrown(thrown)) => Err(thrown.into()),
        };
        if tmp.is_file() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }
}

/// `encodeContent($text)`.
fn encode_content(text: &[u8]) -> PhpArray {
    if std::str::from_utf8(text).is_ok() {
        return map([("text", Value::String(text.into()))]);
    }

    map([
        ("text", Value::from(base64::encode(text))),
        ("encoding", Value::from("base64")),
    ])
}

/// `lock($path, $callback)`.
fn lock<T>(path: &[u8], callback: impl FnOnce() -> Result<T>) -> Result<T> {
    let target = file_path(path)?;
    let dir = directory(&target);

    if !dir.is_dir() && fs::create_dir_all(dir).is_err() && !dir.is_dir() {
        return Err(runtime(about(
            "Unable to create the \"",
            &php2rs_compatibility_tools::value::path::from_path(dir),
            "\" directory.",
        )));
    }

    // the lock lives outside the fixture directory, so that it never ends up committed next to the records
    let Ok(lock) = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(temp_path(path, "lock"))
    else {
        return Err(runtime(about(
            "Unable to open the lock file for \"",
            path,
            "\".",
        )));
    };

    // PHP ignores a flock() that fails; closing the file unlocks it
    let _ = lock.lock();
    let result = callback();
    let _ = lock.unlock();
    result
}

/// `tempPath($path, $extension)`.
fn temp_path(path: &[u8], extension: &str) -> PathBuf {
    let hash = twox_hash::XxHash3_128::oneshot(path);
    std::env::temp_dir().join(format!("sf_har_{hash:032x}.{extension}"))
}

/// `isSameExchange($a, $b)`.
fn is_same_exchange(a: &PhpArray, b: &PhpArray) -> bool {
    let [a, b] = [a, b].map(|entry| Value::Array(entry.clone()));
    [
        ("request", "method"),
        ("request", "url"),
        ("request", "postData"),
        ("response", "status"),
        ("response", "content"),
    ]
    .iter()
    .all(|(part, name)| get(&get(&a, part), name).identical(&get(&get(&b, part), name)))
}

/// `formatHeaders($headers)`.
fn format_headers(headers: &PhpArray) -> PhpArray {
    let mut formatted = PhpArray::new();
    for (name, values) in headers.iter() {
        let values = match values {
            Value::Array(values) => values.values().cloned().collect(),
            value => vec![value.clone()],
        };
        for value in values {
            let header = map([("name", name.to_value()), ("value", value)]);
            let _ = formatted.push(Value::Array(header));
        }
    }
    formatted
}
