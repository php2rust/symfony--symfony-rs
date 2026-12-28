//! Port of Symfony\Component\Translation\Bridge\Phrase\PhraseProvider.php.
//!
//! The provider is generic over its PSR-6 cache pool (the trait has an
//! item type). The dumper is any [`FileDumper`] (upstream's
//! `XliffFileDumper` or a subclass of it). The provider's state that PHP
//! keeps in properties (the Phrase locales, the read and write
//! configurations that each call changes) sits behind mutexes, as calls
//! take `&self`.
//!
//! An error of the cache pool that is not a PHP throwable is the
//! `Psr\Cache\InvalidArgumentException` that `getItem()` declares, with
//! the error's text.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/phrase-translation-provider PhraseProvider.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOL, filter_var};
use php2rs_compatibility_tools::value::url::bin2hex;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use psr_log::LoggerInterface;
use sha1::{Digest as _, Sha1};
use symfony_http_client::http_client_trait::BodyCallback;
use symfony_http_client::shared::ResponseValue;
use symfony_http_client::{HttpClientInterface, Response};
use symfony_mime::part::multipart::form_data_part::{FormKey, FormValue};
use symfony_mime::part::{DataPart, MultipartPart};
use symfony_translation::dumper::FileDumper;
use symfony_translation::exception::{Class, Error, ProviderException};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::ProviderInterface;
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `PhraseProvider::class`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\Phrase\\PhraseProvider";

const MIME_INVALID_ARGUMENT: &str = "Symfony\\Component\\Mime\\Exception\\InvalidArgumentException";

/// `class PhraseProvider implements ProviderInterface`.
pub struct PhraseProvider<P: CacheItemPoolInterface> {
    phrase_locales: Mutex<PhpArray>,
    client: Arc<dyn HttpClientInterface>,
    logger: Arc<dyn LoggerInterface>,
    loader: Arc<dyn LoaderInterface>,
    xliff_file_dumper: Arc<dyn FileDumper>,
    cache: Arc<P>,
    default_locale: String,
    endpoint: String,
    read_config: Mutex<PhpArray>,
    write_config: Mutex<PhpArray>,
    is_fallback_locale_enabled: bool,
}

impl<P: CacheItemPoolInterface> fmt::Debug for PhraseProvider<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PhraseProvider")
            .field("default_locale", &self.default_locale)
            .field("endpoint", &self.endpoint)
            .field(
                "is_fallback_locale_enabled",
                &self.is_fallback_locale_enabled,
            )
            .finish_non_exhaustive()
    }
}

type Result<T> = std::result::Result<T, Thrown>;

fn client_error(e: &symfony_http_client::Exception) -> Thrown {
    e.to_thrown()
}

fn translation_error(e: &Error) -> Thrown {
    e.to_thrown()
}

fn mime_error(e: &symfony_mime::Error) -> Thrown {
    Thrown::new(e.class_name(), e.message().as_bytes().to_vec(), 0)
}

/// A cache pool's error as the PHP throwable it is.
fn cache_error(e: &psr_cache::Throwable) -> Thrown {
    e.downcast_ref::<Thrown>().cloned().unwrap_or_else(|| {
        Thrown::new(
            psr_cache::INVALID_ARGUMENT_EXCEPTION,
            e.to_string().into_bytes(),
            0,
        )
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `(string) $value`; an array is `''` here.
fn string(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// `$array[$key]`, `null` when missing or not an array.
fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .unwrap_or(&Value::Null)
}

/// `str_replace($from, $to, $string)` for one byte.
fn replace_byte(string: &[u8], from: u8, to: u8) -> Vec<u8> {
    string
        .iter()
        .map(|b| if *b == from { to } else { *b })
        .collect()
}

/// `array_multisort($array)`: the entries sorted by value (a stable sort
/// with PHP's comparison), string keys kept, integer keys renumbered.
fn array_multisort(array: &PhpArray) -> PhpArray {
    let mut entries: Vec<(Key, Value)> = array
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    entries.sort_by(|(_, a), (_, b)| php2rs_compatibility_tools::value::ops::compare(a, b));
    let mut sorted = PhpArray::new();
    for (key, value) in entries {
        match key {
            Key::Int(_) => {
                let _ = sorted.push(value);
            }
            Key::Str(_) => {
                sorted.insert(key, value);
            }
        }
    }
    sorted
}

/// `get_debug_type($value)` for the values a form field can hold.
fn debug_type(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(_) => "bool".to_owned(),
        Value::Int(_) => "int".to_owned(),
        Value::Float(_) => "float".to_owned(),
        Value::String(_) => "string".to_owned(),
        Value::Array(_) => "array".to_owned(),
        Value::Object(o) => o.class().to_owned(),
        Value::Resource(_) => "resource".to_owned(),
    }
}

/// A form field's value as `new FormDataPart($fields)` takes it: a string
/// or an array of them.
fn form_value(name: &[u8], value: &Value) -> Result<FormValue> {
    match value {
        Value::String(s) => Ok(FormValue::String(s.as_bytes().to_vec())),
        Value::Array(array) => {
            let mut fields = Vec::new();
            for (key, value) in array.iter() {
                let key = match key {
                    Key::Int(i) => FormKey::Int(*i),
                    Key::Str(s) => FormKey::String(s.as_bytes().to_vec()),
                };
                fields.push((key, form_value(name, value)?));
            }
            Ok(FormValue::Array(fields))
        }
        other => Err(Thrown::new(
            MIME_INVALID_ARGUMENT,
            format!(
                "The value of the form field \"{}\" can only be a string, an array, or an instance of TextPart, \"{}\" given.",
                text(name),
                debug_type(other)
            )
            .into_bytes(),
            0,
        )),
    }
}

/// `date('YmdHis')` in the default time zone.
fn date_ymd_his() -> String {
    let zone = php2rs_compatibility_tools::date::date_default_timezone_get();
    php2rs_compatibility_tools::date::DateTimeImmutable::from_parts(
        php2rs_compatibility_tools::value::clock::time(),
        0,
        zone,
    )
    .format("YmdHis")
}

impl<P: CacheItemPoolInterface + 'static> PhraseProvider<P> {
    /// `new PhraseProvider($client, $logger, $loader, $xliffFileDumper,
    /// $cache, $defaultLocale, $endpoint, $readConfig, $writeConfig,
    /// $isFallbackLocaleEnabled)`.
    #[expect(
        clippy::too_many_arguments,
        reason = "upstream's constructor takes these ten arguments"
    )]
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        logger: Arc<dyn LoggerInterface>,
        loader: Arc<dyn LoaderInterface>,
        xliff_file_dumper: Arc<dyn FileDumper>,
        cache: Arc<P>,
        default_locale: &str,
        endpoint: &str,
        read_config: PhpArray,
        write_config: PhpArray,
        is_fallback_locale_enabled: bool,
    ) -> Self {
        Self {
            phrase_locales: Mutex::new(PhpArray::new()),
            client,
            logger,
            loader,
            xliff_file_dumper,
            cache,
            default_locale: default_locale.to_owned(),
            endpoint: endpoint.to_owned(),
            read_config: Mutex::new(read_config),
            write_config: Mutex::new(write_config),
            is_fallback_locale_enabled,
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

    /// `generateCacheKey($locale, $domain, $options)`.
    fn generate_cache_key(locale: &[u8], domain: &[u8], options: &PhpArray) -> Vec<u8> {
        let options = array_multisort(options);
        let serialized =
            php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(options));
        let mut key = locale.to_vec();
        key.push(b'.');
        key.extend_from_slice(domain);
        key.push(b'.');
        key.extend_from_slice(&bin2hex(&Sha1::digest(serialized.as_bytes())));
        key
    }

    fn get_locale(&self, locale: &[u8]) -> Result<PhpString> {
        if lock(&self.phrase_locales).is_empty() {
            self.init_locales()?;
        }

        let phrase_code = replace_byte(locale, b'_', b'-');
        let phrase_locale = match self.find_locale(&phrase_code) {
            Some(phrase_locale) => phrase_locale,
            None => self.create_locale(&phrase_code)?,
        };

        Ok(string(at(&phrase_locale, "id")))
    }

    fn get_fallback_locale(&self, locale: &[u8]) -> Option<Value> {
        let phrase_locale = self.find_locale(&replace_byte(locale, b'_', b'-'))?;
        match at(at(&phrase_locale, "fallback_locale"), "name") {
            Value::Null => None,
            name => Some(name.clone()),
        }
    }

    fn find_locale(&self, phrase_code: &[u8]) -> Option<Value> {
        let phrase_locales = lock(&self.phrase_locales);
        if let Some(phrase_locale) = phrase_locales.get(&Key::from_bytes(phrase_code))
            && !matches!(phrase_locale, Value::Null)
        {
            return Some(phrase_locale.clone());
        }

        phrase_locales
            .values()
            .find(|phrase_locale| {
                matches!(at(phrase_locale, "name"), Value::String(name) if name.as_bytes() == phrase_code)
            })
            .cloned()
    }

    fn create_locale(&self, locale: &[u8]) -> Result<Value> {
        let mut body = PhpArray::new();
        body.insert("name", Value::string(locale.to_vec()));
        body.insert("code", Value::string(locale.to_vec()));
        body.insert(
            "default",
            Value::Bool(locale == replace_byte(self.default_locale.as_bytes(), b'_', b'-')),
        );
        let mut headers = PhpArray::new();
        headers.insert(
            "Content-Type",
            Value::from("application/x-www-form-urlencoded"),
        );
        let mut options = PhpArray::new();
        options.insert("body", Value::Array(body));
        options.insert("headers", Value::Array(headers));
        let response = self.request("POST", b"locales", options)?;

        let status_code = Self::status(&response)?;
        if status_code != 201 {
            self.logger.error(
                &format!(
                    "Unable to create locale \"{}\" in phrase: \"{}\".",
                    text(locale),
                    Self::content(&response)?
                ),
                Vec::new(),
            );

            return Err(Self::provider_exception(
                status_code,
                &response,
                "Unable to create locale phrase.",
            )?);
        }

        let phrase_locale = Value::Array(response.to_array(true).map_err(|e| client_error(&e))?);
        lock(&self.phrase_locales).insert(
            Key::from_bytes(string(at(&phrase_locale, "code")).as_bytes()),
            phrase_locale.clone(),
        );

        Ok(phrase_locale)
    }

    /// `initLocales()`: the locales of the project by code.
    fn init_locales(&self) -> Result<()> {
        for phrase_locale in self.get_all("locales", &[])? {
            lock(&self.phrase_locales).insert(
                Key::from_bytes(string(at(&phrase_locale, "code")).as_bytes()),
                phrase_locale,
            );
        }

        Ok(())
    }

    /// The locales that `read()` reads: all the project's when none is
    /// given.
    fn locales_to_read(&self, locales: &PhpArray) -> Result<Vec<PhpString>> {
        Ok(if locales.is_empty() {
            if lock(&self.phrase_locales).is_empty() {
                self.init_locales()?;
            }

            // the keys are the codes of the project locales, so reading them all goes through their codes
            lock(&self.phrase_locales)
                .keys()
                .map(|code| match code {
                    Key::Int(code) => PhpString::from(code.to_string()),
                    Key::Str(code) => PhpString::from(replace_byte(code.as_bytes(), b'-', b'_')),
                })
                .collect()
        } else {
            locales.values().map(string).collect()
        })
    }

    /// The domains that `read()` reads.
    fn domains_to_read(&self, domains: &PhpArray) -> Result<Vec<PhpString>> {
        // domains are the tags write() attaches to the keys it uploads
        Ok(if domains.is_empty() {
            self.get_tags()?
        } else {
            domains.values().map(string).collect()
        })
    }

    /// `getTags()`: the names of the project's tags.
    fn get_tags(&self) -> Result<Vec<PhpString>> {
        // the tags Phrase creates on its own, one per upload and one per job, are not domains
        let query = [("exclude_system_tags", Value::from("1"))];
        Ok(self
            .get_all("tags", &query)?
            .iter()
            .map(|tag| string(at(tag, "name")))
            .collect())
    }

    /// The items of all pages of `$what`.
    fn get_all(&self, what: &str, more_query: &[(&str, Value)]) -> Result<Vec<Value>> {
        let mut items = Vec::new();
        let mut page = Value::Int(1);

        loop {
            let mut query = PhpArray::new();
            query.insert("per_page", Value::Int(100));
            query.insert("page", page);
            for (key, value) in more_query {
                query.insert(*key, value.clone());
            }
            let mut options = PhpArray::new();
            options.insert("query", Value::Array(query));
            let response = self.request("GET", what.as_bytes(), options)?;

            let status_code = Self::status(&response)?;
            if status_code != 200 {
                self.logger.error(
                    &format!(
                        "Unable to get {what} from phrase: \"{}\".",
                        Self::content(&response)?
                    ),
                    Vec::new(),
                );

                return Err(Self::provider_exception(
                    status_code,
                    &response,
                    &format!("Unable to get {what} from phrase."),
                )?);
            }

            let data = response.to_array(true).map_err(|e| client_error(&e))?;
            items.extend(data.values().cloned());

            let headers = response.get_headers(true).map_err(|e| client_error(&e))?;
            let pagination = headers
                .get(&Key::from("pagination"))
                .and_then(Value::as_array)
                .and_then(|values| values.get(&Key::Int(0)))
                .map_or_else(|| PhpString::from("{}"), string);
            let decoded = php2rs_compatibility_tools::value::json::decode_assoc(
                pagination.as_bytes(),
                512,
                false,
            )
            .unwrap_or_default();
            page = at(&decoded, "next_page").clone();
            if matches!(page, Value::Null) {
                return Ok(items);
            }
        }
    }

    /// `throwProviderException($statusCode, $response, $message)`: the
    /// exception to throw (always an `Err`).
    fn provider_exception(status_code: i64, response: &Response, message: &str) -> Result<Thrown> {
        let headers = response.get_headers(false).map_err(|e| client_error(&e))?;
        let header = |name: &str| {
            headers
                .get(&Key::from(name))
                .and_then(Value::as_array)
                .and_then(|values| values.get(&Key::Int(0)))
                .map_or_else(String::new, |value| text(string(value).as_bytes()))
        };

        let message = if status_code == 429 {
            format!(
                "Rate limit exceeded ({}). please wait {} seconds.",
                header("x-rate-limit-limit"),
                header("x-rate-limit-reset")
            )
        } else if status_code <= 500 {
            message.to_owned()
        } else {
            "Provider server error.".to_owned()
        };

        Ok(
            ProviderException::new(message, ResponseValue::object(Arc::clone(response)), 0)
                .to_thrown(),
        )
    }
}

impl<P: CacheItemPoolInterface + 'static> ProviderInterface for PhraseProvider<P> {
    fn class(&self) -> &str {
        CLASS
    }

    fn to_php_string(&self) -> PhpString {
        format!("phrase://{}", self.endpoint).into()
    }

    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        for catalogue in translator_bag.get_catalogues() {
            for domain in catalogue.get_domains().values().map(string) {
                let domain = domain.as_bytes();
                if catalogue.all(Some(domain)).is_empty() {
                    continue;
                }

                let locale = catalogue.get_locale();
                let phrase_locale = self.get_locale(locale.as_bytes())?;

                let mut dumper_options = PhpArray::new();
                dumper_options.insert("default_locale", Value::from(self.default_locale.as_str()));
                let content = self
                    .xliff_file_dumper
                    .format_catalogue(&catalogue, domain, &dumper_options)
                    .map_err(|e| translation_error(&e))?;
                // sprintf('%d-%s-%s.xlf', date('YmdHis'), ...): the digits
                // fit an int.
                let filename = format!(
                    "{}-{}-{}.xlf",
                    date_ymd_his(),
                    text(domain),
                    text(locale.as_bytes())
                );

                let fields = {
                    let mut write_config = lock(&self.write_config);
                    write_config.insert("tags", Value::string(domain.to_vec()));
                    write_config.insert("locale_id", Value::String(phrase_locale));
                    write_config.clone()
                };
                let mut form = Vec::new();
                for (key, value) in fields.iter() {
                    // array_merge($this->writeConfig, ['file' => ...])
                    if matches!(key, Key::Str(s) if s.as_bytes() == b"file") {
                        continue;
                    }
                    let name = match key {
                        Key::Int(i) => i.to_string().into_bytes(),
                        Key::Str(s) => s.as_bytes().to_vec(),
                    };
                    let key = match key {
                        Key::Int(i) => FormKey::Int(*i),
                        Key::Str(s) => FormKey::String(s.as_bytes().to_vec()),
                    };
                    form.push((key, form_value(&name, value)?));
                }
                let file = DataPart::new(
                    content,
                    Some(filename.as_bytes()),
                    Some("application/xml"),
                    None,
                )
                .map_err(|e| mime_error(&e))?;
                form.push((FormKey::from("file"), FormValue::from(file)));

                let form_data = MultipartPart::form_data(form);
                let mut pieces = form_data
                    .body_to_iterable()
                    .map_err(|e| mime_error(&e))?
                    .into_iter()
                    .filter(|piece| !piece.is_empty());
                let mut headers = Vec::new();
                for (_, header) in form_data
                    .get_prepared_headers()
                    .map_err(|e| mime_error(&e))?
                    .all()
                {
                    headers.push(Value::string(
                        header.to_string().map_err(|e| mime_error(&e))?,
                    ));
                }
                let mut options = PhpArray::new();
                // $formData->bodyToIterable(): the client pulls its pieces.
                options.insert(
                    "body",
                    BodyCallback::object(move |_size| Ok(pieces.next().unwrap_or_default())),
                );
                options.insert("headers", Value::Array(PhpArray::list(headers)));
                let response = self.request("POST", b"uploads", options)?;

                let status_code = Self::status(&response)?;
                if status_code != 201 {
                    self.logger.error(
                        &format!(
                            "Unable to upload translations for domain \"{}\" to phrase: \"{}\".",
                            text(domain),
                            Self::content(&response)?
                        ),
                        Vec::new(),
                    );

                    return Err(Self::provider_exception(
                        status_code,
                        &response,
                        "Unable to upload translations to phrase.",
                    )?);
                }
            }
        }

        Ok(())
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>> {
        let translator_bag = TranslatorBag::new();

        let locales = self.locales_to_read(locales)?;
        let domains = self.domains_to_read(domains)?;

        for locale in locales {
            let phrase_locale = self.get_locale(locale.as_bytes())?;

            for domain in &domains {
                let read_config = {
                    let mut read_config = lock(&self.read_config);
                    read_config.insert("tags", Value::String(domain.clone()));

                    if self.is_fallback_locale_enabled
                        && let Some(fallback_locale) = self.get_fallback_locale(locale.as_bytes())
                    {
                        read_config.insert("fallback_locale_id", fallback_locale);
                    }
                    read_config.clone()
                };

                let cache_key =
                    Self::generate_cache_key(locale.as_bytes(), domain.as_bytes(), &read_config);
                let mut cache_item = self
                    .cache
                    .get_item(&cache_key)
                    .map_err(|e| cache_error(&e))?;

                let mut headers = PhpArray::new();
                let mut cached_response = None;

                if cache_item.is_hit() {
                    let cached = cache_item.get();
                    if !matches!(cached, Value::Null) {
                        headers.insert("If-None-Match", at(&cached, "etag").clone());
                        cached_response = Some(cached);
                    }
                }

                let mut url = b"locales/".to_vec();
                url.extend_from_slice(phrase_locale.as_bytes());
                url.extend_from_slice(b"/download");
                let mut options = PhpArray::new();
                options.insert("query", Value::Array(read_config));
                options.insert("headers", Value::Array(headers));
                let response = self.request("GET", &url, options)?;

                let status_code = Self::status(&response)?;
                if status_code != 200 && status_code != 304 {
                    self.logger.error(
                        &format!(
                            "Unable to get translations for locale \"{}\" from phrase: \"{}\".",
                            text(locale.as_bytes()),
                            Self::content(&response)?
                        ),
                        Vec::new(),
                    );

                    return Err(Self::provider_exception(
                        status_code,
                        &response,
                        "Unable to get translations from phrase.",
                    )?);
                }

                let content = match (&cached_response, status_code) {
                    (Some(cached), 304) => string(at(cached, "content")),
                    _ => response.get_content(true).map_err(|e| client_error(&e))?,
                };

                if !content.as_bytes().starts_with(b"<?xml") {
                    return Err(Error::new(
                        Class::InvalidResource,
                        format!(
                            "Phrase did not return XLIFF content for locale \"{}\" and domain \"{}\".",
                            text(locale.as_bytes()),
                            text(domain.as_bytes())
                        ),
                    )
                    .to_thrown());
                }

                let catalogue = self
                    .loader
                    .load(content.as_bytes(), locale.as_bytes(), domain.as_bytes())
                    .map_err(|e| translation_error(&e))?;
                translator_bag
                    .add_catalogue(catalogue)
                    .map_err(|e| translation_error(&e))?;

                // using weak etags, responses for requests with fallback
                // locale enabled can not be reliably cached...
                if !self.is_fallback_locale_enabled {
                    let headers = response.get_headers(false).map_err(|e| client_error(&e))?;
                    let first = |name: &str| {
                        headers
                            .get(&Key::from(name))
                            .and_then(Value::as_array)
                            .and_then(|values| values.get(&Key::Int(0)))
                            .cloned()
                            .unwrap_or_default()
                    };
                    let mut value = PhpArray::new();
                    value.insert("etag", first("etag"));
                    value.insert("modified", first("last-modified"));
                    value.insert("content", Value::String(content));
                    cache_item.set(Value::Array(value));
                    self.cache.save(&cache_item);
                }
            }
        }

        Ok(Arc::new(translator_bag))
    }

    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        // array_unique(array_merge(...$keys)): the key names, first
        // occurrence kept.
        let mut keys: Vec<PhpString> = Vec::new();

        for catalogue in translator_bag.get_catalogues() {
            for domain in catalogue.get_domains().values().map(string) {
                for key in catalogue.all(Some(domain.as_bytes())).keys() {
                    let key = match key {
                        Key::Int(i) => PhpString::from(i.to_string()),
                        Key::Str(s) => s.clone(),
                    };
                    if !keys.contains(&key) {
                        keys.push(key);
                    }
                }
            }
        }

        // preg_replace('/([\s:,])/', '\\\\\\\\$1', $v): two backslashes
        // before each space, colon or comma.
        let names = keys.iter().map(|key| {
            let mut name = Vec::new();
            for byte in key.as_bytes() {
                if matches!(
                    byte,
                    b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c | b':' | b','
                ) {
                    name.extend_from_slice(b"\\\\");
                }
                name.push(*byte);
            }
            name
        });

        for name in names {
            let mut q = b"name:".to_vec();
            q.extend_from_slice(&name);
            let mut query = PhpArray::new();
            query.insert("q", Value::string(q));
            let mut options = PhpArray::new();
            options.insert("query", Value::Array(query));
            let response = self.request("DELETE", b"keys", options)?;

            let status_code = Self::status(&response)?;
            if status_code != 200 {
                self.logger.error(
                    &format!(
                        "Unable to delete key \"{}\" in phrase: \"{}\".",
                        text(&name),
                        Self::content(&response)?
                    ),
                    Vec::new(),
                );

                return Err(Self::provider_exception(
                    status_code,
                    &response,
                    "Unable to delete key in phrase.",
                )?);
            }
        }

        Ok(())
    }
}

/// `filter_var($value, FILTER_VALIDATE_BOOL)` is `true`.
pub(crate) fn is_true(value: &Value) -> bool {
    matches!(
        filter_var(value, FILTER_VALIDATE_BOOL, &Value::Int(0)),
        Ok(Value::Bool(true))
    )
}
