//! Port of Symfony\Component\Translation\Bridge\Lokalise\LokaliseProvider.php.
//!
//! In Lokalise, file names are Symfony's translation domains, keys are the
//! translation keys and translations are the translated messages.
//!
//! The asynchronous export (a project too big for `files/export`) reads
//! the downloaded ZIP archive in memory, where upstream writes it to a
//! temporary file and extracts it to a temporary directory: the contents
//! are the same (one directory per language, its files read in the sorted
//! order of `scandir()`), and no file is written. An archive that ZIP
//! cannot open is the `\ValueError` "Invalid or uninitialized Zip object"
//! that `ZipArchive::extractTo()` throws for it; an entry that does not
//! decompress is upstream's "Failed to unzip" `RuntimeException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lokalise-translation-provider LokaliseProvider.php

use std::collections::BTreeMap;
use std::fmt;
use std::io::{Cursor, Read as _};
use std::sync::Arc;
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_log::LoggerInterface;
use symfony_http_client::shared::ResponseValue;
use symfony_http_client::{HttpClientInterface, Response};
use symfony_translation::exception::{Class, Error, ProviderException};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::ProviderInterface;
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `LokaliseProvider::class`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\Lokalise\\LokaliseProvider";

const LOKALISE_GET_KEYS_LIMIT: i64 = 5000;
const PROJECT_TOO_BIG_STATUS_CODE: i64 = 413;
const FAILED_PROCESS_STATUS: [&str; 2] = ["cancelled", "failed"];
const SUCESS_PROCESS_STATUS: &str = "finished";

/// `final class LokaliseProvider implements ProviderInterface`.
pub struct LokaliseProvider {
    client: Arc<dyn HttpClientInterface>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: String,
    endpoint: String,
}

impl fmt::Debug for LokaliseProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LokaliseProvider")
            .field("default_locale", &self.default_locale)
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

type Result<T> = std::result::Result<T, Thrown>;

/// The key ids by key name, as upstream's `[$keyName => $keyId]` arrays.
type KeyIds = PhpArray;

fn client_error(e: &symfony_http_client::Exception) -> Thrown {
    e.to_thrown()
}

fn translation_error(e: &Error) -> Thrown {
    e.to_thrown()
}

/// `new ProviderException($message, $response)`.
fn provider_exception(message: String, response: &Response) -> Thrown {
    ProviderException::new(message, ResponseValue::object(Arc::clone(response)), 0).to_thrown()
}

fn runtime_exception(message: &str) -> Thrown {
    Error::new(Class::Runtime, message).to_thrown()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `(string) $value`; an array is `''` here.
fn string(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// `(string) $key`.
fn key_string(key: &Key) -> PhpString {
    match key {
        Key::Int(i) => i.to_string().into(),
        Key::Str(s) => s.clone(),
    }
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// `$array[$key]`, `null` when missing or not an array.
fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .unwrap_or(&Value::Null)
}

/// `(int) $string`: the leading digits (with a sign), `0` without any.
fn leading_int(bytes: &[u8]) -> i64 {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();
    digits.parse::<i64>().map_or(0, |n| sign * n)
}

/// `$a + $b`: the entries of `$b` whose key `$a` does not have are added.
fn union(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut result = a.clone();
    for (key, value) in b.iter() {
        if result.get(key).is_none() {
            result.insert(key.clone(), value.clone());
        }
    }
    result
}

/// `array_reduce($keys, fn ($carry, $keyItem) => $carry[$keyItem['key_name']['web']] = $keyItem['key_id'])`.
fn key_ids(keys: &Value) -> KeyIds {
    let mut result = PhpArray::new();
    if let Some(keys) = keys.as_array() {
        for key_item in keys.values() {
            let name = string(at(at(key_item, "key_name"), "web"));
            result.insert(
                Key::from_bytes(name.as_bytes()),
                at(key_item, "key_id").clone(),
            );
        }
    }
    result
}

/// `getLokaliseFilenameFromDomain($domain)`.
fn get_lokalise_filename_from_domain(domain: &[u8]) -> Value {
    let mut name = domain.to_vec();
    name.extend_from_slice(b".xliff");
    Value::string(name)
}

/// `str_replace('-', '_', $language)`.
fn underscored(language: &[u8]) -> Vec<u8> {
    language
        .iter()
        .map(|b| if *b == b'-' { b'_' } else { *b })
        .collect()
}

/// `str_replace('.xliff', '', $filename)`.
fn without_xliff(filename: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(filename.len());
    let mut rest = filename;
    while !rest.is_empty() {
        if rest.starts_with(b".xliff") {
            rest = &rest[6..];
        } else {
            out.push(rest[0]);
            rest = &rest[1..];
        }
    }
    out
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    let mut array = PhpArray::new();
    for value in values {
        let _ = array.push(value);
    }
    Value::Array(array)
}

fn object(entries: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    Value::Array(array)
}

/// `['json' => $json]`.
fn json(json: Value) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("json", json);
    options
}

/// The `filenames` of a key: the web one, and `null` for the others.
fn filenames(domain: &[u8]) -> Value {
    object(vec![
        ("web", get_lokalise_filename_from_domain(domain)),
        // There is a bug in Lokalise with "Per platform key names" option
        // enabled, we need to provide a filename for all platforms.
        ("ios", Value::Null),
        ("android", Value::Null),
        ("other", Value::Null),
    ])
}

/// `getZipContents()` of the extracted `$archive`: `[$lang][$name]['content']`.
fn get_zip_contents(archive: &[u8]) -> Result<PhpArray> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).map_err(|_| {
        Error::new(Class::ValueError, "Invalid or uninitialized Zip object").to_thrown()
    })?;

    // The extracted tree: the language directories, then their entries
    // (a file's content; a directory reads as '').
    let mut tree: BTreeMap<Vec<u8>, BTreeMap<Vec<u8>, Vec<u8>>> = BTreeMap::new();
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|_| runtime_exception("Failed to unzip translations from Lokalize."))?;
        let path = entry.name_raw().to_vec();
        let is_dir = entry.is_dir();
        let parts: Vec<&[u8]> = path
            .split(|b| *b == b'/')
            .filter(|part| !part.is_empty())
            .collect();
        let Some((lang, rest)) = parts.split_first() else {
            continue;
        };
        if rest.is_empty() {
            if is_dir {
                tree.entry(lang.to_vec()).or_default();
            }
            // A file at the top: scandir() of it gives no entries.
            continue;
        }
        let names = tree.entry(lang.to_vec()).or_default();
        if rest.len() == 1 && !is_dir {
            let mut content = Vec::new();
            entry
                .read_to_end(&mut content)
                .map_err(|_| runtime_exception("Failed to unzip translations from Lokalize."))?;
            names.insert(rest[0].to_vec(), content);
        } else {
            // A directory inside the language's: file_get_contents() of it
            // reads nothing.
            names.entry(rest[0].to_vec()).or_default();
        }
    }

    let mut contents = PhpArray::new();
    for (lang, names) in tree {
        // Lokalise returns languages with "-" separator, we need to
        // reformat them to "_" separator.
        let lang = Key::from_bytes(&underscored(&lang));
        for (name, content) in names {
            let mut files = contents
                .get(&lang)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            files.insert(
                Key::from_bytes(&name),
                object(vec![("content", Value::string(content))]),
            );
            contents.insert(lang.clone(), Value::Array(files));
        }
    }

    Ok(contents)
}

impl LokaliseProvider {
    /// `new LokaliseProvider($client, $loader, $logger, $defaultLocale,
    /// $endpoint)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        loader: Arc<dyn LoaderInterface>,
        logger: Arc<dyn LoggerInterface>,
        default_locale: &str,
        endpoint: &str,
    ) -> Self {
        Self {
            client,
            loader,
            logger,
            default_locale: default_locale.to_owned(),
            endpoint: endpoint.to_owned(),
        }
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.client
            .request(method, url, options)
            .map_err(|e| client_error(&e))
    }

    fn status(response: &Response) -> Result<i64> {
        response.get_status_code().map_err(|e| client_error(&e))
    }

    fn content(response: &Response) -> Result<String> {
        let content = response.get_content(false).map_err(|e| client_error(&e))?;
        Ok(text(content.as_bytes()))
    }

    fn to_array(response: &Response, throw: bool) -> Result<Value> {
        response
            .to_array(throw)
            .map(Value::Array)
            .map_err(|e| client_error(&e))
    }

    /// Logs `"$message: \"$content\"."` for a failed response; a status of
    /// 429, or of 500 or more, is a `ProviderException` with `"$message."`.
    fn fail(&self, message: &str, response: &Response, status_code: i64) -> Result<()> {
        self.logger.error(
            &format!("{message}: \"{}\".", Self::content(response)?),
            Vec::new(),
        );

        if status_code == 429 || status_code >= 500 {
            return Err(provider_exception(format!("{message}."), response));
        }

        Ok(())
    }

    /// The JSON of `files/export` and `files/async-download`.
    fn export_json(locales: &PhpArray, domains: &PhpArray) -> PhpArray {
        json(object(vec![
            ("format", Value::from("symfony_xliff")),
            ("original_filenames", Value::Bool(true)),
            ("filter_langs", list(locales.values().cloned())),
            (
                "filter_filenames",
                list(
                    domains
                        .values()
                        .map(|domain| get_lokalise_filename_from_domain(string(domain).as_bytes())),
                ),
            ),
            ("export_empty_as", Value::from("skip")),
            ("replace_breaks", Value::Bool(false)),
        ]))
    }

    fn export_files(&self, locales: &PhpArray, domains: &PhpArray) -> Result<PhpArray> {
        let response =
            self.request("POST", b"files/export", Self::export_json(locales, domains))?;
        let status_code = Self::status(&response)?;

        if status_code == 406 {
            return Ok(PhpArray::new());
        }

        if status_code == PROJECT_TOO_BIG_STATUS_CODE {
            // The "zip" extension is always there: the archive reader is
            // built in.
            return self.export_files_async(locales, domains);
        }

        if status_code != 200 {
            return Err(provider_exception(
                format!(
                    "Unable to export translations from Lokalise: \"{}\".",
                    Self::content(&response)?
                ),
                &response,
            ));
        }

        let files = Self::to_array(&response, false)?;
        let mut result = PhpArray::new();
        if let Some(files) = at(&files, "files").as_array() {
            for (language, files) in files.iter() {
                // Lokalise returns languages with "-" separator, we need to
                // reformat them to "_" separator.
                let language = underscored(key_string(language).as_bytes());
                result.insert(Key::from_bytes(&language), files.clone());
            }
        }

        Ok(result)
    }

    /// `exportFilesAsync()`: see
    /// <https://developers.lokalise.com/reference/download-files-async>.
    fn export_files_async(&self, locales: &PhpArray, domains: &PhpArray) -> Result<PhpArray> {
        let response = self.request(
            "POST",
            b"files/async-download",
            Self::export_json(locales, domains),
        )?;

        if Self::status(&response)? != 200 {
            return Err(provider_exception(
                format!(
                    "Unable to export translations from Lokalise: \"{}\".",
                    Self::content(&response)?
                ),
                &response,
            ));
        }

        let process_id = string(at(&Self::to_array(&response, true)?, "process_id"));
        let download_url = loop {
            let mut url = b"processes/".to_vec();
            url.extend_from_slice(process_id.as_bytes());
            let response = self.request("GET", &url, PhpArray::new())?;
            let process = at(&Self::to_array(&response, true)?, "process").clone();
            let status = at(&process, "status");
            let status_is =
                |name: &str| matches!(status, Value::String(s) if s.as_bytes() == name.as_bytes());
            if FAILED_PROCESS_STATUS.iter().any(|name| status_is(name)) {
                return Err(provider_exception(
                    format!(
                        "Unable to export translations from Lokalise: \"{}\".",
                        Self::content(&response)?
                    ),
                    &response,
                ));
            }
            if status_is(SUCESS_PROCESS_STATUS) {
                break string(at(at(&process, "details"), "download_url"));
            }
            std::thread::sleep(Duration::from_millis(500));
        };

        let mut options = PhpArray::new();
        options.insert("buffer", Value::Bool(false));
        let response = self.request("GET", download_url.as_bytes(), options)?;
        if Self::status(&response)? != 200 {
            return Err(provider_exception(
                format!(
                    "Unable to download translations file from Lokalise: \"{}\".",
                    Self::content(&response)?
                ),
                &response,
            ));
        }

        let mut archive = Vec::new();
        for item in self.client.stream(vec![Arc::clone(&response)], None) {
            let (_, chunk) = item.map_err(|e| client_error(&e))?;
            let content = chunk.get_content().map_err(|e| client_error(&e))?;
            archive.extend_from_slice(content.as_bytes());
        }

        get_zip_contents(&archive)
    }

    fn create_keys(&self, keys: &[Value], domain: &[u8]) -> Result<KeyIds> {
        let keys_to_create: Vec<Value> = keys
            .iter()
            .map(|key| {
                object(vec![
                    ("key_name", Value::String(string(key))),
                    ("platforms", list([Value::from("web")])),
                    ("filenames", filenames(domain)),
                ])
            })
            .collect();

        let mut responses = Vec::new();

        for chunk in keys_to_create.chunks(500) {
            responses.push(self.request(
                "POST",
                b"keys",
                json(object(vec![("keys", list(chunk.iter().cloned()))])),
            )?);
        }

        let mut created_keys = PhpArray::new();

        for response in responses {
            let status_code = Self::status(&response)?;
            if status_code != 200 {
                self.logger.error(
                    &format!(
                        "Unable to create keys to Lokalise: \"{}\".",
                        Self::content(&response)?
                    ),
                    Vec::new(),
                );

                if status_code == 429 || status_code >= 500 {
                    return Err(provider_exception(
                        "Unable to create keys to Lokalise.".to_owned(),
                        &response,
                    ));
                }

                continue;
            }

            let keys = Self::to_array(&response, false)?;
            for (key, value) in key_ids(at(&keys, "keys")).iter() {
                created_keys.insert(key.clone(), value.clone());
            }
        }

        Ok(created_keys)
    }

    /// Translations will be created for keys without existing translations.
    /// Translations will be updated for keys with existing translations.
    fn update_translations(
        &self,
        keys_by_domain: &[(PhpString, KeyIds)],
        translator_bag: &dyn TranslatorBagInterface,
    ) -> Result<()> {
        let catalogues = translator_bag.get_catalogues();
        let mut keys_to_update = Vec::new();

        for (domain, keys) in keys_by_domain {
            let domain = domain.as_bytes();
            for (key_name, key_id) in keys.iter() {
                let key_name = key_string(key_name);
                let translations = catalogues.iter().filter_map(|catalogue| {
                    // Message could be not found because the catalogue is
                    // empty. We must not send the key in place of the
                    // message to avoid wrong message update on the
                    // provider.
                    let message = catalogue.get(key_name.as_bytes(), domain);
                    (message != key_name).then(|| {
                        object(vec![
                            ("language_iso", Value::String(catalogue.get_locale())),
                            ("translation", Value::String(message)),
                        ])
                    })
                });
                keys_to_update.push(object(vec![
                    ("key_id", key_id.clone()),
                    ("platforms", list([Value::from("web")])),
                    ("filenames", filenames(domain)),
                    ("translations", list(translations)),
                ]));
            }
        }

        if keys_to_update.is_empty() {
            return Ok(());
        }

        let response = self.request(
            "PUT",
            b"keys",
            json(object(vec![("keys", list(keys_to_update))])),
        )?;

        let status_code = Self::status(&response)?;
        if status_code != 200 {
            self.fail(
                "Unable to create/update translations to Lokalise",
                &response,
                status_code,
            )?;
        }

        Ok(())
    }

    fn get_keys_ids(&self, keys: &[Value], domain: &[u8], page: i64) -> Result<KeyIds> {
        let filter_keys = keys
            .iter()
            .map(|key| string(key).as_bytes().to_vec())
            .collect::<Vec<_>>()
            .join(&b","[..]);
        let mut options = PhpArray::new();
        options.insert(
            "query",
            object(vec![
                ("filter_keys", Value::string(filter_keys)),
                (
                    "filter_filenames",
                    get_lokalise_filename_from_domain(domain),
                ),
                ("limit", Value::Int(LOKALISE_GET_KEYS_LIMIT)),
                ("page", Value::Int(page)),
            ]),
        );
        let response = self.request("GET", b"keys", options)?;

        let status_code = Self::status(&response)?;
        if status_code != 200 {
            self.fail(
                "Unable to get keys ids from Lokalise",
                &response,
                status_code,
            )?;
        }

        let keys_from_response = Self::to_array(&response, false)?;
        let mut result = key_ids(at(&keys_from_response, "keys"));

        let headers = response.get_headers(false).map_err(|e| client_error(&e))?;
        let keys_total_count = headers
            .get(&Key::from("x-pagination-total-count"))
            .and_then(Value::as_array)
            .and_then(|values| values.values().next())
            .map_or(0, |value| leading_int(string(value).as_bytes()));

        if keys_total_count == 0 {
            return Ok(result);
        }

        // ceil($keysTotalCount / self::LOKALISE_GET_KEYS_LIMIT)
        let pages = if keys_total_count > 0 {
            (keys_total_count - 1) / LOKALISE_GET_KEYS_LIMIT + 1
        } else {
            keys_total_count / LOKALISE_GET_KEYS_LIMIT
        };
        if page < pages {
            // array_replace()
            for (key, id) in self.get_keys_ids(keys, domain, page + 1)?.iter() {
                result.insert(key.clone(), id.clone());
            }
        }

        Ok(result)
    }

    fn ensure_all_locales_are_created(
        &self,
        translator_bag: &dyn TranslatorBagInterface,
    ) -> Result<()> {
        let provider_languages = self.get_languages()?;
        let missing_languages: Vec<Value> = translator_bag
            .get_catalogues()
            .iter()
            .map(symfony_translation::message_catalogue::MessageCatalogue::get_locale)
            .filter(|locale| {
                !provider_languages
                    .iter()
                    .any(|language| matches!(language, Value::String(s) if s == locale))
            })
            .map(Value::String)
            .collect();

        if !missing_languages.is_empty() {
            self.create_languages(missing_languages)?;
        }

        Ok(())
    }

    fn get_languages(&self) -> Result<Vec<Value>> {
        let response = self.request("GET", b"languages", PhpArray::new())?;

        let status_code = Self::status(&response)?;
        if status_code != 200 {
            self.fail(
                "Unable to get languages from Lokalise",
                &response,
                status_code,
            )?;

            return Ok(Vec::new());
        }

        let response_content = Self::to_array(&response, false)?;

        // array_column($responseContent['languages'], 'lang_iso')
        Ok(at(&response_content, "languages")
            .as_array()
            .map_or_else(Vec::new, |languages| {
                languages
                    .values()
                    .filter_map(|language| {
                        language
                            .as_array()
                            .and_then(|language| language.get(&Key::from("lang_iso")))
                            .cloned()
                    })
                    .collect()
            }))
    }

    fn create_languages(&self, languages: Vec<Value>) -> Result<()> {
        let response = self.request(
            "POST",
            b"languages",
            json(object(vec![(
                "languages",
                list(
                    languages
                        .into_iter()
                        .map(|language| object(vec![("lang_iso", language)])),
                ),
            )])),
        )?;

        let status_code = Self::status(&response)?;
        if status_code != 200 {
            self.fail(
                "Unable to create languages on Lokalise",
                &response,
                status_code,
            )?;
        }

        Ok(())
    }
}

impl ProviderInterface for LokaliseProvider {
    fn class(&self) -> &str {
        CLASS
    }

    fn to_php_string(&self) -> PhpString {
        format!("lokalise://{}", self.endpoint).into()
    }

    /// Lokalise API recommends sending payload in chunks of up to 500 keys
    /// per request.
    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let default_catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(|e| translation_error(&e))?;

        self.ensure_all_locales_are_created(translator_bag)?;
        let mut keys_by_domain: Vec<(PhpString, KeyIds)> = Vec::new();

        for domain in default_catalogue.get_domains().values().map(string) {
            let existing = self.get_keys_ids(&[], domain.as_bytes(), 1)?;
            if let Some((_, keys)) = keys_by_domain.iter_mut().find(|(d, _)| *d == domain) {
                *keys = union(keys, &existing);
            } else {
                keys_by_domain.push((domain, existing));
            }
        }

        let mut keys_to_create = Vec::new();

        for (domain, existing_keys) in &keys_by_domain {
            let existing: Vec<PhpString> = existing_keys.keys().map(key_string).collect();
            let keys: Vec<Value> = default_catalogue
                .all(Some(domain.as_bytes()))
                .keys()
                .filter(|key| !existing.contains(&key_string(key)))
                .map(key_value)
                .collect();
            keys_to_create.push(keys);
        }

        for ((domain, keys_ids), keys) in keys_by_domain.iter_mut().zip(keys_to_create) {
            let created = self.create_keys(&keys, domain.as_bytes())?;
            *keys_ids = union(&created, keys_ids);
        }

        self.update_translations(&keys_by_domain, translator_bag)
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>> {
        let translator_bag = TranslatorBag::new();
        let translations = self.export_files(locales, domains)?;

        for (locale, files) in translations.iter() {
            let locale = key_string(locale);
            let Some(files) = files.as_array() else {
                continue;
            };
            for (filename, content) in files.iter() {
                let filename = key_string(filename);
                let content = string(at(content, "content"));
                if !content.as_bytes().starts_with(b"<?xml") {
                    return Err(Error::new(
                        Class::InvalidResource,
                        format!(
                            "Lokalise did not return XLIFF content for locale \"{}\" and file \"{}\".",
                            text(locale.as_bytes()),
                            text(filename.as_bytes())
                        ),
                    )
                    .to_thrown());
                }

                let catalogue = self
                    .loader
                    .load(
                        content.as_bytes(),
                        locale.as_bytes(),
                        &without_xliff(filename.as_bytes()),
                    )
                    .map_err(|e| translation_error(&e))?;
                translator_bag
                    .add_catalogue(catalogue)
                    .map_err(|e| translation_error(&e))?;
            }
        }

        Ok(Arc::new(translator_bag))
    }

    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(|e| translation_error(&e))?;

        let mut keys_ids = Vec::new();

        for domain in catalogue.get_domains().values().map(string) {
            let messages = catalogue.all(Some(domain.as_bytes()));
            let keys_to_delete: Vec<Value> = messages.keys().map(key_value).collect();

            if keys_to_delete.is_empty() {
                continue;
            }

            // Lokalise reads a comma as a separator: such a key is found
            // among all the keys of the file.
            let has_comma = keys_to_delete
                .iter()
                .any(|key| string(key).as_bytes().contains(&b','));
            let filter: &[Value] = if has_comma { &[] } else { &keys_to_delete };
            keys_ids.extend(
                self.get_keys_ids(filter, domain.as_bytes(), 1)?
                    .iter()
                    .filter(|(key, _)| messages.contains_key(key))
                    .map(|(_, id)| id.clone()),
            );
        }

        if keys_ids.is_empty() {
            return Ok(());
        }

        let response = self.request(
            "DELETE",
            b"keys",
            json(object(vec![("keys", list(keys_ids))])),
        )?;

        if Self::status(&response)? != 200 {
            return Err(provider_exception(
                format!(
                    "Unable to delete keys from Lokalise: \"{}\".",
                    Self::content(&response)?
                ),
                &response,
            ));
        }

        Ok(())
    }
}
