//! Port of Symfony\Component\Translation\Bridge\Loco\LocoProvider.php.
//!
//! In Loco, tags are Symfony's translation domains, assets are the
//! translation keys and translations are the translated messages.
//!
//! The responses that PHP keeps in an `SplObjectStorage` are kept here
//! beside what PHP stores for them, and a streamed response is found again
//! by its identity.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/loco-translation-provider LocoProvider.php

use std::fmt;
use std::sync::Arc;

use php_value::url::rawurlencode;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_log::LoggerInterface;
use symfony_http_client::shared::ResponseValue;
use symfony_http_client::{HttpClientInterface, Response};
use symfony_translation::exception::{Class, Error, ProviderException};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::message_catalogue::{INTL_DOMAIN_SUFFIX, MessageCatalogue};
use symfony_translation::provider::ProviderInterface;
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `LocoProvider::class`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\Loco\\LocoProvider";

/// `final class LocoProvider implements ProviderInterface`.
pub struct LocoProvider {
    client: Arc<dyn HttpClientInterface>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: String,
    endpoint: String,
    translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
    restrict_to_status: Option<String>,
}

impl fmt::Debug for LocoProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocoProvider")
            .field("default_locale", &self.default_locale)
            .field("endpoint", &self.endpoint)
            .field("restrict_to_status", &self.restrict_to_status)
            .finish_non_exhaustive()
    }
}

/// `$response->getStatusCode()` and friends: an HTTP client exception, as
/// thrown.
type Result<T> = std::result::Result<T, Thrown>;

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

/// A PHP string as text, for messages.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// An array key as the string PHP's `foreach` gives to string functions.
fn key_string(key: &Key) -> PhpString {
    match key {
        Key::Int(i) => PhpString::from(i.to_string()),
        Key::Str(s) => s.clone(),
    }
}

/// `(string) $value`; an array is `''` here.
fn string(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// `str_contains()`.
fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// The request options `['body' => $body]`.
fn body(body: Value) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("body", body);
    options
}

/// `[$key => $value, ...]`.
fn array<const N: usize>(entries: [(&str, Value); N]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// The response of `responses` that `response` is (`$responses[$response]`).
fn find<'a, T>(responses: &'a [(Response, T)], response: &Response) -> Option<&'a T> {
    responses
        .iter()
        .find(|(r, _)| std::ptr::addr_eq(Arc::as_ptr(r), Arc::as_ptr(response)))
        .map(|(_, value)| value)
}

/// What a read request was for.
struct ReadRequest {
    locale: PhpString,
    domain: PhpString,
    previous_catalogue: Option<MessageCatalogue>,
}

impl LocoProvider {
    /// `new LocoProvider($client, $loader, $logger, $defaultLocale,
    /// $endpoint, $translatorBag, $restrictToStatus)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        loader: Arc<dyn LoaderInterface>,
        logger: Arc<dyn LoggerInterface>,
        default_locale: &str,
        endpoint: &str,
        translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
        restrict_to_status: Option<&str>,
    ) -> Self {
        Self {
            client,
            loader,
            logger,
            default_locale: default_locale.to_owned(),
            endpoint: endpoint.to_owned(),
            translator_bag,
            restrict_to_status: restrict_to_status.map(str::to_owned),
        }
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.client
            .request(method, url, options)
            .map_err(|e| client_error(&e))
    }

    /// `getAssetsIds($domain)`: Loco's own ids of the domain's assets.
    fn get_assets_ids(&self, domain: &[u8]) -> Result<Vec<Value>> {
        let mut query = PhpArray::new();
        query.insert("filter", Value::string(domain));
        let mut options = PhpArray::new();
        options.insert("query", Value::Array(query));
        let response = self.request("GET", b"assets", options)?;

        let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
        if status_code != 200 {
            let content = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!(
                    "Unable to get assets from Loco: \"{}\".",
                    text(content.as_bytes())
                ),
                Vec::new(),
            );

            if status_code >= 500 {
                return Err(provider_exception(
                    "Unable to get assets from Loco.".to_owned(),
                    &response,
                ));
            }
        }

        let assets = response.to_array(false).map_err(|e| client_error(&e))?;
        Ok(assets
            .values()
            .map(|asset| {
                asset
                    .as_array()
                    .and_then(|asset| asset.get(&Key::from("id")))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect())
    }

    /// `createAssets($keys, $domain)`: the ids of the assets Loco created.
    fn create_assets(&self, keys: &[PhpString], domain: &[u8]) -> Result<Vec<PhpString>> {
        let mut responses = Vec::new();
        for key in keys {
            let mut id = domain.to_vec();
            id.extend_from_slice(b"__");
            id.extend_from_slice(key.as_bytes());
            let body = array([
                // must be globally unique, not only per domain
                ("id", Value::string(id)),
                ("text", Value::String(key.clone())),
                ("type", Value::from("text")),
                ("default", Value::from("untranslated")),
            ]);
            responses.push((
                key.clone(),
                self.request("POST", b"assets", self::body(Value::Array(body)))?,
            ));
        }

        let mut created_ids = Vec::new();
        for (key, response) in responses {
            let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
            if status_code == 201 {
                let created = response.to_array(false).map_err(|e| client_error(&e))?;
                created_ids.push(string(
                    created.get(&Key::from("id")).unwrap_or(&Value::Null),
                ));
            } else {
                let content = response.get_content(false).map_err(|e| client_error(&e))?;
                self.logger.error(
                    &format!(
                        "Unable to add new translation key \"{}\" to Loco: (status code: \"{status_code}\") \"{}\".",
                        text(key.as_bytes()),
                        text(content.as_bytes())
                    ),
                    Vec::new(),
                );

                if status_code >= 500 {
                    return Err(provider_exception(
                        format!(
                            "Unable to add new translation key \"{}\" to Loco: (status code: \"{status_code}\").",
                            text(key.as_bytes())
                        ),
                        &response,
                    ));
                }
            }
        }

        Ok(created_ids)
    }

    /// `translateAssets($translations, $locale)`.
    fn translate_assets(&self, translations: &PhpArray, locale: &[u8]) -> Result<()> {
        let mut responses = Vec::new();
        for (id, message) in translations.iter() {
            let id = key_string(id);
            let mut url = b"translations/".to_vec();
            url.extend(rawurlencode(id.as_bytes()));
            url.push(b'/');
            url.extend(rawurlencode(locale));
            let mut headers = PhpArray::new();
            headers.insert("Content-Type", Value::from("text/plain"));
            let mut options = body(message.clone());
            options.insert("headers", Value::Array(headers));
            responses.push((id, self.request("POST", &url, options)?));
        }

        for (id, response) in responses {
            let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
            if status_code != 200 {
                let content = response.get_content(false).map_err(|e| client_error(&e))?;
                self.logger.error(
                    &format!(
                        "Unable to add translation for key \"{}\" in locale \"{}\" to Loco: \"{}\".",
                        text(id.as_bytes()),
                        text(locale),
                        text(content.as_bytes())
                    ),
                    Vec::new(),
                );

                if status_code >= 500 {
                    return Err(provider_exception(
                        format!(
                            "Unable to add translation for key \"{}\" in locale \"{}\" to Loco.",
                            text(id.as_bytes()),
                            text(locale)
                        ),
                        &response,
                    ));
                }
            }
        }

        Ok(())
    }

    /// `tagsAssets($idsByTags)`.
    fn tags_assets(&self, ids_by_tags: Vec<(PhpString, Vec<PhpString>)>) -> Result<()> {
        let tags = self.get_tags()?;
        let tags: Vec<PhpString> = tags.values().map(string).collect();
        let new_tags: Vec<PhpString> = ids_by_tags
            .iter()
            .map(|(tag, _)| tag.clone())
            .filter(|tag| !tags.contains(tag))
            .collect();
        if !new_tags.is_empty() {
            self.create_tags(&new_tags)?;
        }

        // (tag, asset id) by response.
        let mut responses: Vec<(Response, (PhpString, Option<PhpString>))> = Vec::new();

        // Loco API allows to tag multiple assets at once by joining their IDs with commas.
        // That means IDs containing commas must be tagged individually.
        let mut ids_by_tags = ids_by_tags;
        for (tag, ids) in &mut ids_by_tags {
            let mut kept = Vec::new();
            for id in ids.drain(..) {
                if !contains(id.as_bytes(), b",") {
                    kept.push(id);
                    continue;
                }

                let mut url = b"assets/".to_vec();
                url.extend(rawurlencode(id.as_bytes()));
                url.extend_from_slice(b"/tags");
                let body = array([("name", Value::String(tag.clone()))]);
                let response = self.request("POST", &url, self::body(Value::Array(body)))?;
                responses.push((response, (tag.clone(), Some(id))));
            }
            *ids = kept;
        }

        for (tag, ids) in &ids_by_tags {
            if ids.is_empty() {
                continue;
            }

            let mut url = b"tags/".to_vec();
            url.extend(rawurlencode(tag.as_bytes()));
            url.extend_from_slice(b".json");
            let joined = ids
                .iter()
                .map(PhpString::as_bytes)
                .collect::<Vec<_>>()
                .join(&b","[..]);
            let response = self.request("POST", &url, body(Value::string(joined)))?;
            responses.push((response, (tag.clone(), None)));
        }

        let handles = responses.iter().map(|(r, _)| Arc::clone(r)).collect();
        for item in self.client.stream(handles, None) {
            let (response, chunk) = item.map_err(|e| client_error(&e))?;
            if chunk.is_first().map_err(|e| client_error(&e))?
                && response.get_status_code().map_err(|e| client_error(&e))? == 200
            {
                response.cancel();
            }
            if !chunk.is_last().map_err(|e| client_error(&e))? {
                continue;
            }

            let Some((tag, asset_id)) = find(&responses, &response) else {
                continue;
            };
            let asset = asset_id.as_ref().map_or_else(
                || "s".to_owned(),
                |asset_id| format!(" \"{}\"", text(asset_id.as_bytes())),
            );
            let content = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!(
                    "Unable to tag asset{asset} with \"{}\" on Loco: \"{}\".",
                    text(tag.as_bytes()),
                    text(content.as_bytes())
                ),
                Vec::new(),
            );

            if response.get_status_code().map_err(|e| client_error(&e))? >= 500 {
                return Err(provider_exception(
                    format!(
                        "Unable to tag asset{asset} with \"{}\" on Loco.",
                        text(tag.as_bytes())
                    ),
                    &response,
                ));
            }
        }

        Ok(())
    }

    /// `createTags($tags)`.
    fn create_tags(&self, tags: &[PhpString]) -> Result<()> {
        let mut responses = Vec::new();
        for tag in tags {
            let body = array([("name", Value::String(tag.clone()))]);
            let response = self.request("POST", b"tags.json", self::body(Value::Array(body)))?;
            responses.push((response, tag.clone()));
        }

        let handles = responses.iter().map(|(r, _)| Arc::clone(r)).collect();
        for item in self.client.stream(handles, None) {
            let (response, chunk) = item.map_err(|e| client_error(&e))?;
            if chunk.is_first().map_err(|e| client_error(&e))?
                && response.get_status_code().map_err(|e| client_error(&e))? == 201
            {
                response.cancel();
            }
            if !chunk.is_last().map_err(|e| client_error(&e))? {
                continue;
            }

            let Some(tag) = find(&responses, &response) else {
                continue;
            };
            let content = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!(
                    "Unable to create tag \"{}\" on Loco: \"{}\".",
                    text(tag.as_bytes()),
                    text(content.as_bytes())
                ),
                Vec::new(),
            );

            if response.get_status_code().map_err(|e| client_error(&e))? >= 500 {
                return Err(provider_exception(
                    format!("Unable to create tag \"{}\" on Loco.", text(tag.as_bytes())),
                    &response,
                ));
            }
        }

        Ok(())
    }

    /// `getTags()`.
    fn get_tags(&self) -> Result<PhpArray> {
        let response = self.request("GET", b"tags.json", PhpArray::new())?;
        let content = response.to_array(false).map_err(|e| client_error(&e))?;

        if response.get_status_code().map_err(|e| client_error(&e))? != 200 {
            let body = response.get_content(false).map_err(|e| client_error(&e))?;
            return Err(provider_exception(
                format!("Unable to get tags on Loco: \"{}\".", text(body.as_bytes())),
                &response,
            ));
        }

        Ok(content)
    }

    /// `createLocale($locale)`.
    fn create_locale(&self, locale: &[u8]) -> Result<()> {
        let body = array([("code", Value::string(locale))]);
        let response = self.request("POST", b"locales", self::body(Value::Array(body)))?;

        let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
        if status_code != 201 {
            let content = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!(
                    "Unable to create locale \"{}\" on Loco: \"{}\".",
                    text(locale),
                    text(content.as_bytes())
                ),
                Vec::new(),
            );

            if status_code >= 500 {
                return Err(provider_exception(
                    format!("Unable to create locale \"{}\" on Loco.", text(locale)),
                    &response,
                ));
            }
        }

        Ok(())
    }

    /// `getLocales()`: the codes of Loco's locales.
    fn get_locales(&self) -> Result<Vec<Value>> {
        let response = self.request("GET", b"locales", PhpArray::new())?;
        let content = response.to_array(false).map_err(|e| client_error(&e))?;

        if response.get_status_code().map_err(|e| client_error(&e))? != 200 {
            let body = response.get_content(false).map_err(|e| client_error(&e))?;
            return Err(provider_exception(
                format!(
                    "Unable to get locales on Loco: \"{}\".",
                    text(body.as_bytes())
                ),
                &response,
            ));
        }

        Ok(content
            .values()
            .map(|locale| {
                locale
                    .as_array()
                    .and_then(|locale| locale.get(&Key::from("code")))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect())
    }

    /// `retrieveKeyFromId($id, $domain)`.
    fn retrieve_key_from_id(id: &[u8], domain: &[u8]) -> Vec<u8> {
        let mut prefix = domain.to_vec();
        prefix.extend_from_slice(b"__");
        id.strip_prefix(prefix.as_slice()).unwrap_or(id).to_vec()
    }

    /// The first chunk of a read response: a missing locale is skipped, an
    /// unmodified one is the previous catalogue's messages.
    fn read_first(
        &self,
        response: &Response,
        request: &ReadRequest,
        translator_bag: &TranslatorBag,
    ) -> Result<()> {
        let ReadRequest {
            locale,
            domain,
            previous_catalogue,
        } = request;
        let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
        if status_code == 404 {
            self.logger.warning(
                &format!(
                    "Locale \"{}\" for domain \"{}\" does not exist in Loco.",
                    text(locale.as_bytes()),
                    text(domain.as_bytes())
                ),
                Vec::new(),
            );

            response.cancel();

            return Ok(());
        }

        if status_code == 304 {
            self.logger.info(
                &format!(
                    "No modifications found for locale \"{}\" and domain \"{}\" in Loco.",
                    text(locale.as_bytes()),
                    text(domain.as_bytes())
                ),
                Vec::new(),
            );

            let catalogue = MessageCatalogue::new(locale.clone(), PhpArray::new());
            let Some(previous_catalogue) = previous_catalogue else {
                return Err(Thrown::new(
                    "Error",
                    "Call to a member function all() on null",
                    0,
                ));
            };
            let mut previous_messages = previous_catalogue.all(Some(domain.as_bytes()));

            if !domain.as_bytes().ends_with(INTL_DOMAIN_SUFFIX.as_bytes()) {
                let mut intl_domain = domain.as_bytes().to_vec();
                intl_domain.extend_from_slice(INTL_DOMAIN_SUFFIX.as_bytes());
                let intl = previous_catalogue.all(Some(&intl_domain));
                previous_messages = previous_messages
                    .iter()
                    .filter(|(key, _)| intl.get(key).is_none())
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect();
            }
            for (key, message) in previous_messages.iter() {
                catalogue.set(
                    &Self::retrieve_key_from_id(key_string(key).as_bytes(), domain.as_bytes()),
                    string(message).as_bytes(),
                    domain.as_bytes(),
                );
            }

            copy_catalogue_metadata(previous_catalogue, &catalogue, domain.as_bytes());

            translator_bag
                .add_catalogue(catalogue)
                .map_err(|e| translation_error(&e))?;

            response.cancel();
        }

        Ok(())
    }

    /// The last chunk of a read response: the domain's messages, read
    /// from the XLIFF content.
    fn read_last(
        &self,
        response: &Response,
        request: &ReadRequest,
        translator_bag: &TranslatorBag,
    ) -> Result<()> {
        let ReadRequest {
            locale,
            domain,
            previous_catalogue,
        } = request;
        let response_content = response.get_content(false).map_err(|e| client_error(&e))?;

        if response.get_status_code().map_err(|e| client_error(&e))? != 200 {
            return Err(provider_exception(
                format!(
                    "Unable to read the Loco response: {}",
                    text(response_content.as_bytes())
                ),
                response,
            ));
        }

        if !response_content.as_bytes().starts_with(b"<?xml") {
            return Err(Error::new(
                Class::InvalidResource,
                format!(
                    "Loco did not return XLIFF content for locale \"{}\" and domain \"{}\".",
                    text(locale.as_bytes()),
                    text(domain.as_bytes())
                ),
            )
            .to_thrown());
        }

        let loco_catalogue = self
            .loader
            .load(
                response_content.as_bytes(),
                locale.as_bytes(),
                domain.as_bytes(),
            )
            .map_err(|e| translation_error(&e))?;
        let catalogue = MessageCatalogue::new(locale.clone(), PhpArray::new());

        for (key, message) in loco_catalogue.all(Some(domain.as_bytes())).iter() {
            catalogue.set(
                &Self::retrieve_key_from_id(key_string(key).as_bytes(), domain.as_bytes()),
                string(message).as_bytes(),
                domain.as_bytes(),
            );
        }

        if let Some(previous_catalogue) = previous_catalogue {
            copy_catalogue_metadata(previous_catalogue, &catalogue, domain.as_bytes());
        }

        let headers = response.get_headers(false).map_err(|e| client_error(&e))?;
        if let Some(last_modified) = headers
            .get(&Key::from("last-modified"))
            .and_then(Value::as_array)
            .and_then(|values| values.get(&Key::Int(0)))
            .filter(|value| !matches!(value, Value::Null))
        {
            catalogue.set_catalogue_metadata(
                b"last-modified",
                last_modified.clone(),
                domain.as_bytes(),
            );
        }

        translator_bag
            .add_catalogue(catalogue)
            .map_err(|e| translation_error(&e))
    }
}

/// `foreach ($previousCatalogue->getCatalogueMetadata('', $domain) ?? [] as
/// $key => $value) $catalogue->setCatalogueMetadata($key, $value, $domain)`.
fn copy_catalogue_metadata(from: &MessageCatalogue, to: &MessageCatalogue, domain: &[u8]) {
    if let Value::Array(metadata) = from.get_catalogue_metadata(b"", domain) {
        for (key, value) in metadata.iter() {
            to.set_catalogue_metadata(key_string(key).as_bytes(), value.clone(), domain);
        }
    }
}

impl ProviderInterface for LocoProvider {
    fn class(&self) -> &str {
        CLASS
    }

    fn to_php_string(&self) -> PhpString {
        match self
            .restrict_to_status
            .as_deref()
            .filter(|status| !status.is_empty() && *status != "0")
        {
            Some(status) => format!("loco://{}?status={status}", self.endpoint).into(),
            None => format!("loco://{}", self.endpoint).into(),
        }
    }

    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(|e| translation_error(&e))?;

        let mut assets_to_tag = Vec::new();
        for (domain, messages) in catalogue.all(None).iter() {
            let domain = key_string(domain);
            let keys: Vec<PhpString> = messages.as_array().map_or_else(Vec::new, |messages| {
                messages.keys().map(key_string).collect()
            });
            let created_ids = self.create_assets(&keys, domain.as_bytes())?;
            if !created_ids.is_empty() {
                assets_to_tag.push((domain, created_ids));
            }
        }
        if !assets_to_tag.is_empty() {
            self.tags_assets(assets_to_tag)?;
        }

        for catalogue in translator_bag.get_catalogues() {
            let locale = catalogue.get_locale();

            let locales = self.get_locales()?;
            if !locales
                .iter()
                .any(|code| matches!(code, Value::String(code) if *code == locale))
            {
                self.create_locale(locale.as_bytes())?;
            }

            for (domain, messages) in catalogue.all(None).iter() {
                let domain = key_string(domain);
                let messages = messages.as_array().cloned().unwrap_or_default();
                let mut keys_ids_map = PhpArray::new();

                for id in self.get_assets_ids(domain.as_bytes())? {
                    let id = string(&id);
                    keys_ids_map.insert(
                        Key::from_bytes(&Self::retrieve_key_from_id(
                            id.as_bytes(),
                            domain.as_bytes(),
                        )),
                        Value::String(id),
                    );
                }

                let mut assets = PhpArray::new();
                for (key, id) in keys_ids_map.iter() {
                    if let Some(message) = messages.get(key).filter(|m| !matches!(m, Value::Null)) {
                        assets.insert(Key::from_bytes(string(id).as_bytes()), message.clone());
                    }
                }

                self.translate_assets(&assets, locale.as_bytes())?;
            }
        }

        Ok(())
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>> {
        let domains: Vec<PhpString> = if domains.is_empty() {
            vec![PhpString::from("*")]
        } else {
            domains.values().map(string).collect()
        };
        let translator_bag = TranslatorBag::new();
        let mut responses: Vec<(Response, ReadRequest)> = Vec::new();

        for locale in locales.values().map(string) {
            for domain in &domains {
                let previous_catalogue = match &self.translator_bag {
                    Some(bag) => Some(
                        bag.get_catalogue(Some(&text(locale.as_bytes())))
                            .map_err(|e| translation_error(&e))?,
                    ),
                    None => None,
                };

                let mut url = b"export/locale/".to_vec();
                url.extend(rawurlencode(locale.as_bytes()));
                url.extend_from_slice(b".xlf");
                let query = array([
                    (
                        "filter",
                        if domain.as_bytes() == b"*" {
                            Value::from("")
                        } else {
                            Value::String(domain.clone())
                        },
                    ),
                    (
                        "status",
                        Value::from(
                            self.restrict_to_status
                                .as_deref()
                                .unwrap_or("translated,blank-translation"),
                        ),
                    ),
                ]);
                let headers = array([(
                    "If-Modified-Since",
                    previous_catalogue
                        .as_ref()
                        .map_or(Value::Null, |catalogue| {
                            catalogue.get_catalogue_metadata(b"last-modified", domain.as_bytes())
                        }),
                )]);
                let options = array([
                    ("query", Value::Array(query)),
                    ("headers", Value::Array(headers)),
                ]);
                let response = self.request("GET", &url, options)?;
                responses.push((
                    response,
                    ReadRequest {
                        locale: locale.clone(),
                        domain: domain.clone(),
                        previous_catalogue,
                    },
                ));
            }
        }

        let handles = responses.iter().map(|(r, _)| Arc::clone(r)).collect();
        for item in self.client.stream(handles, None) {
            let (response, chunk) = item.map_err(|e| client_error(&e))?;
            let Some(request) = find(&responses, &response) else {
                continue;
            };

            if chunk.is_first().map_err(|e| client_error(&e))? {
                self.read_first(&response, request, &translator_bag)?;
            } else if chunk.is_last().map_err(|e| client_error(&e))? {
                self.read_last(&response, request, &translator_bag)?;
            }
        }

        Ok(Arc::new(translator_bag))
    }

    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let mut responses: Vec<(Response, PhpString)> = Vec::new();
        let mut deleted_ids: Vec<PhpString> = Vec::new();

        for catalogue in translator_bag.get_catalogues() {
            for (domain, messages) in catalogue.all(None).iter() {
                let Some(messages) = messages.as_array() else {
                    continue;
                };
                for key in messages.keys() {
                    let mut id = key_string(domain).as_bytes().to_vec();
                    id.extend_from_slice(b"__");
                    id.extend_from_slice(key_string(key).as_bytes());
                    let id = PhpString::from(id);
                    if deleted_ids.contains(&id) {
                        continue;
                    }

                    let mut url = b"assets/".to_vec();
                    url.extend(rawurlencode(id.as_bytes()));
                    url.extend_from_slice(b".json");
                    responses.push((self.request("DELETE", &url, PhpArray::new())?, id.clone()));
                    deleted_ids.push(id);
                }
            }
        }

        let handles = responses.iter().map(|(r, _)| Arc::clone(r)).collect();
        for item in self.client.stream(handles, None) {
            let (response, chunk) = item.map_err(|e| client_error(&e))?;
            let Some(asset_id) = find(&responses, &response) else {
                continue;
            };
            if chunk.is_first().map_err(|e| client_error(&e))? {
                let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
                if status_code == 403 {
                    self.logger.error(
                        &format!(
                            "The API key used does not have sufficient permissions to delete asset \"{}\".",
                            text(asset_id.as_bytes())
                        ),
                        Vec::new(),
                    );
                    response.cancel();

                    return Err(provider_exception(
                        format!(
                            "Unable to delete translation key \"{}\" to Loco: forbidden.",
                            text(asset_id.as_bytes())
                        ),
                        &response,
                    ));
                }
                if status_code == 200 || status_code == 404 {
                    response.cancel();
                }
            } else if chunk.is_last().map_err(|e| client_error(&e))? {
                let content = response.get_content(false).map_err(|e| client_error(&e))?;
                self.logger.error(
                    &format!(
                        "Unable to delete translation key \"{}\" to Loco: \"{}\".",
                        text(asset_id.as_bytes()),
                        text(content.as_bytes())
                    ),
                    Vec::new(),
                );

                if response.get_status_code().map_err(|e| client_error(&e))? >= 500 {
                    return Err(provider_exception(
                        format!(
                            "Unable to delete translation key \"{}\" to Loco.",
                            text(asset_id.as_bytes())
                        ),
                        &response,
                    ));
                }
            }
        }

        Ok(())
    }
}
