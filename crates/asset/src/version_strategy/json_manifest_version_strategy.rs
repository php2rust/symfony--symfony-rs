//! Port of Symfony\Component\Asset\VersionStrategy\JsonManifestVersionStrategy.php:
//! the versioned path of each asset, read from a JSON manifest (a file or
//! a URL) such as Webpack Encore writes.
//!
//! The manifest is read once, on the first call, as upstream reads it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset VersionStrategy/JsonManifestVersionStrategy.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_client::HttpClientInterface;
use symfony_http_client_contracts::exception::ExceptionInterface;

use super::VersionStrategyInterface;
use crate::exception::{Class, Error, Result};
use crate::php::{scheme_starts_with, strtolower};

const CLASS: &str = "Symfony\\Component\\Asset\\VersionStrategy\\JsonManifestVersionStrategy";

/// `class JsonManifestVersionStrategy`.
pub struct JsonManifestVersionStrategy {
    manifest_path: Vec<u8>,
    http_client: Option<Arc<dyn HttpClientInterface>>,
    strict_mode: bool,
    manifest_data: Mutex<Option<PhpArray>>,
}

impl fmt::Debug for JsonManifestVersionStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JsonManifestVersionStrategy")
            .field(
                "manifest_path",
                &String::from_utf8_lossy(&self.manifest_path),
            )
            .field("strict_mode", &self.strict_mode)
            .finish_non_exhaustive()
    }
}

impl JsonManifestVersionStrategy {
    /// `new JsonManifestVersionStrategy($manifestPath, $httpClient,
    /// $strictMode)`: a remote (`http*`) manifest needs an HTTP client.
    pub fn new(
        manifest_path: impl Into<Vec<u8>>,
        http_client: Option<Arc<dyn HttpClientInterface>>,
        strict_mode: bool,
    ) -> Result<Self> {
        let manifest_path = manifest_path.into();
        if http_client.is_none() && scheme_starts_with(&manifest_path, b"http") {
            return Err(Error::new(
                Class::Logic,
                format!(
                    r#"The "{CLASS}" class needs an HTTP client to use a remote manifest. Try running "composer require symfony/http-client"."#
                ),
            ));
        }

        Ok(Self {
            manifest_path,
            http_client,
            strict_mode,
            manifest_data: Mutex::new(None),
        })
    }

    fn manifest_path_text(&self) -> String {
        String::from_utf8_lossy(&self.manifest_path).into_owned()
    }

    /// Reads the manifest (`$this->manifestData`).
    fn load_manifest(&self) -> Result<PhpArray> {
        if let Some(http_client) = &self.http_client
            && scheme_starts_with(&self.manifest_path, b"http")
        {
            let mut headers = PhpArray::new();
            headers.insert(
                Key::from_bytes(b"accept"),
                Value::from(PhpString::from(b"application/json".to_vec())),
            );
            let mut options = PhpArray::new();
            options.insert(Key::from_bytes(b"headers"), Value::Array(headers));
            let data = http_client
                .request("GET", &self.manifest_path, options)
                .and_then(|response| response.to_array(true));
            return match data {
                Ok(data) => Ok(data),
                Err(e) => match e.kind().interface() {
                    Some(ExceptionInterface::Decoding) => Err(Error::new(
                        Class::Runtime,
                        format!(
                            r#"Error parsing JSON from asset manifest URL "{}"."#,
                            self.manifest_path_text()
                        ),
                    )
                    .with_previous(e.into())),
                    Some(ExceptionInterface::Client) => {
                        if self.strict_mode {
                            return Err(Error::new(
                                Class::Runtime,
                                format!(
                                    r#"Error loading JSON from asset manifest URL "{}"."#,
                                    self.manifest_path_text()
                                ),
                            )
                            .with_previous(e.into()));
                        }
                        Ok(PhpArray::new())
                    }
                    _ => Err(e.into()),
                },
            };
        }

        if !symfony_finder::fs::is_file(&self.manifest_path) {
            if self.strict_mode {
                return Err(Error::new(
                    Class::Runtime,
                    format!(
                        r#"Asset manifest file "{}" does not exist. Did you forget to build the assets with npm or yarn?"#,
                        self.manifest_path_text()
                    ),
                ));
            }
            return Ok(PhpArray::new());
        }

        let content = symfony_finder::fs::read(&self.manifest_path).map_err(|message| {
            Error::new(
                Class::PhpError,
                format!(
                    "file_get_contents({}): Failed to open stream: {message}",
                    self.manifest_path_text()
                ),
            )
        })?;
        match php2rs_compatibility_tools::value::json::decode_assoc(&content, 512, false) {
            Ok(Value::Array(data)) => Ok(data),
            Ok(other) => Err(Error::new(
                Class::PhpError,
                format!(
                    "Cannot assign {} to property {CLASS}::$manifestData of type array",
                    debug_type(&other)
                ),
            )),
            Err(e) => {
                let mut message = format!(
                    r#"Error parsing JSON from asset manifest file "{}": "#,
                    self.manifest_path_text()
                )
                .into_bytes();
                message.extend_from_slice(e.message().as_bytes());
                Err(Error::new(Class::Runtime, message)
                    .with_previous(Error::new(Class::Json, e.message().as_bytes().to_vec())))
            }
        }
    }

    /// `getManifestPath($path)`: the versioned path, or `None` when the
    /// manifest has none (an `AssetNotFoundException` in strict mode).
    fn get_manifest_path(&self, path: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut manifest_data = self
            .manifest_data
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if manifest_data.is_none() {
            *manifest_data = Some(self.load_manifest()?);
        }
        let data = manifest_data.as_ref().cloned().unwrap_or_default();
        drop(manifest_data);

        match data.get(&Key::from_bytes(path)) {
            None | Some(Value::Null) => {}
            Some(value) => return string_return(value).map(Some),
        }

        let (mut file, mut fragment) = split_before(path, b'#');
        let mut query = None;
        if !is_set(&data, file)
            && let (name, Some(rest)) = split_before(path, b'?')
        {
            // search in the full path, as the name of the file can contain a "#"
            file = name;
            let (own_query, own_fragment) = split_before(&rest[1..], b'#');
            query = Some(own_query);
            fragment = own_fragment;
        }

        if let Some(value) = data
            .get(&Key::from_bytes(file))
            .filter(|value| !value.is_null())
        {
            let value = string_return(value)?;
            let (url, url_fragment) = split_before(&value, b'#');
            let mut url = url.to_vec();
            if let Some(query) = query {
                url.push(if url.contains(&b'?') { b'&' } else { b'?' });
                url.extend_from_slice(query);
            }
            url.extend_from_slice(fragment.or(url_fragment).unwrap_or_default());

            return Ok(Some(url));
        }

        if self.strict_mode {
            let mut message = format!(
                r#"Asset "{}" not found in manifest "{}"."#,
                String::from_utf8_lossy(path),
                self.manifest_path_text()
            )
            .into_bytes();
            let alternatives = find_alternatives(path, &data);
            if !alternatives.is_empty() {
                message.extend_from_slice(br#" Did you mean one of these? ""#);
                message.extend_from_slice(&alternatives.join(&b"\", \""[..]));
                message.extend_from_slice(b"\".");
            }
            return Err(Error::asset_not_found(message, alternatives));
        }

        Ok(None)
    }
}

impl VersionStrategyInterface for JsonManifestVersionStrategy {
    fn get_version(&self, path: &[u8]) -> Result<Vec<u8>> {
        self.apply_version(path)
    }

    fn apply_version(&self, path: &[u8]) -> Result<Vec<u8>> {
        // `$this->getManifestPath($path) ?: $path`
        Ok(match self.get_manifest_path(path)? {
            Some(versioned) if !versioned.is_empty() && versioned != b"0" => versioned,
            _ => path.to_vec(),
        })
    }
}

/// `text` before the first `delimiter`, and the rest from it on.
fn split_before(text: &[u8], delimiter: u8) -> (&[u8], Option<&[u8]>) {
    match text.iter().position(|&b| b == delimiter) {
        Some(pos) => (&text[..pos], Some(&text[pos..])),
        None => (text, None),
    }
}

/// `isset($this->manifestData[$file])`.
fn is_set(data: &PhpArray, file: &[u8]) -> bool {
    data.get(&Key::from_bytes(file))
        .is_some_and(|value| !value.is_null())
}

/// A manifest value as the `?string` return type: a string, or a scalar
/// converted to one (the file does not declare strict types).
fn string_return(value: &Value) -> Result<Vec<u8>> {
    match value {
        Value::String(text) => Ok(text.as_bytes().to_vec()),
        Value::Int(number) => Ok(number.to_string().into_bytes()),
        Value::Bool(true) => Ok(b"1".to_vec()),
        Value::Bool(false) => Ok(Vec::new()),
        other => Err(Error::new(
            Class::PhpError,
            format!(
                "{CLASS}::getManifestPath(): Return value must be of type ?string, {} returned",
                debug_type(other)
            ),
        )),
    }
}

/// The text of a manifest key or value for the alternatives' comparison.
fn text_of(value: &Value) -> Vec<u8> {
    match value {
        Value::String(text) => text.as_bytes().to_vec(),
        Value::Int(number) => number.to_string().into_bytes(),
        Value::Bool(true) => b"1".to_vec(),
        _ => Vec::new(),
    }
}

/// `findAlternatives($path, $manifestData)`: the keys whose key or value
/// is close to `path` (an edit distance of at most a third of its
/// length) or whose key contains it, closest first.
fn find_alternatives(path: &[u8], manifest_data: &PhpArray) -> Vec<Vec<u8>> {
    let path = strtolower(path);
    let mut alternatives: Vec<(Vec<u8>, usize)> = Vec::new();
    let mut add = |key: &[u8], lev: usize| {
        if let Some(existing) = alternatives.iter_mut().find(|(k, _)| k == key) {
            existing.1 = existing.1.min(lev);
        } else {
            alternatives.push((key.to_vec(), lev));
        }
    };
    for (key, value) in manifest_data.iter() {
        let key = match key {
            Key::Int(number) => number.to_string().into_bytes(),
            Key::Str(text) => text.as_bytes().to_vec(),
        };
        let lower_key = strtolower(&key);
        let key_contains_path = contains(&lower_key, &path);
        let lev = php2rs_compatibility_tools::value::string::levenshtein(&path, &lower_key);
        if lev * 3 <= path.len() || key_contains_path {
            add(&key, lev);
        }
        let lev = php2rs_compatibility_tools::value::string::levenshtein(
            &path,
            &strtolower(&text_of(value)),
        );
        if lev * 3 <= path.len() || key_contains_path {
            add(&key, lev);
        }
    }
    // asort() is stable since PHP 8.0.
    alternatives.sort_by_key(|(_, lev)| *lev);
    alternatives.into_iter().map(|(key, _)| key).collect()
}

/// `false !== stripos($haystack, $needle)` on lower-cased bytes.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty()
        || haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

/// `get_debug_type($value)`.
fn debug_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Resource(_) => "resource",
    }
}
