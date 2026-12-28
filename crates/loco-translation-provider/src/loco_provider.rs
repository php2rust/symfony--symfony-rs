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

use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_log::LoggerInterface;
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_http_client::shared::ResponseValue;
use symfony_http_client::{HttpClientInterface, Response};
use symfony_translation::dumper::{FileDumper, XliffFileDumper};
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
    endpoint: String,
    translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
    restrict_to_status: Option<String>,
    dumper: Arc<dyn FileDumper>,
}

impl fmt::Debug for LocoProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocoProvider")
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

/// The deprecation of a constructor's `$defaultLocale`.
pub(crate) fn trigger_default_locale_deprecation(class: &str) {
    trigger_deprecation(
        b"symfony/loco-translation-provider",
        b"8.2",
        format!("\"{class}\" constructor \"$defaultLocale\" parameter has no effect and will be removed in version 9.0.").as_bytes(),
    );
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
    filter: PhpString,
    domain: PhpString,
    previous_catalogue: Option<MessageCatalogue>,
}

impl LocoProvider {
    /// `new LocoProvider($client, $loader, $logger, $endpoint,
    /// $translatorBag, $restrictToStatus, $dumper)`: without a dumper, a
    /// new `XliffFileDumper`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        loader: Arc<dyn LoaderInterface>,
        logger: Arc<dyn LoggerInterface>,
        endpoint: &str,
        translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
        restrict_to_status: Option<&str>,
        dumper: Option<Arc<dyn FileDumper>>,
    ) -> Self {
        Self {
            client,
            loader,
            logger,
            endpoint: endpoint.to_owned(),
            translator_bag,
            restrict_to_status: restrict_to_status.map(str::to_owned),
            dumper: dumper.unwrap_or_else(|| Arc::new(XliffFileDumper::default())),
        }
    }

    /// The deprecated form with a `$defaultLocale` before `$endpoint`,
    /// which has no effect.
    #[expect(
        clippy::too_many_arguments,
        reason = "upstream's deprecated constructor"
    )]
    pub fn with_default_locale(
        client: Arc<dyn HttpClientInterface>,
        loader: Arc<dyn LoaderInterface>,
        logger: Arc<dyn LoggerInterface>,
        _default_locale: &str,
        endpoint: &str,
        translator_bag: Option<Arc<dyn TranslatorBagInterface>>,
        restrict_to_status: Option<&str>,
        dumper: Option<Arc<dyn FileDumper>>,
    ) -> Self {
        trigger_default_locale_deprecation(CLASS);

        Self::new(
            client,
            loader,
            logger,
            endpoint,
            translator_bag,
            restrict_to_status,
            dumper,
        )
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.client
            .request(method, url, options)
            .map_err(|e| client_error(&e))
    }

    /// `createMissingLocales($translatorBag)`.
    fn create_missing_locales(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let locales: Vec<PhpString> = translator_bag
            .get_catalogues()
            .iter()
            .map(MessageCatalogue::get_locale)
            .collect();
        let known = self.get_locales()?;
        let mut missing_locales: Vec<PhpString> = Vec::new();
        for locale in locales {
            if !known.contains(&locale) && !missing_locales.contains(&locale) {
                missing_locales.push(locale);
            }
        }

        let mut responses: Vec<(Response, PhpString)> = Vec::new();
        for locale in missing_locales {
            let options = array([
                (
                    "body",
                    Value::Array(array([("code", Value::String(locale.clone()))])),
                ),
                ("user_data", Value::String(locale.clone())),
            ]);
            responses.push((self.request("POST", b"locales", options)?, locale));
        }

        let handles = responses.iter().map(|(r, _)| Arc::clone(r)).collect();
        for item in self.client.stream(handles, None) {
            let (response, _) = item.map_err(|e| client_error(&e))?;
            if response.get_status_code().map_err(|e| client_error(&e))? != 201 {
                let locale = find(&responses, &response).cloned().unwrap_or_default();
                return Err(provider_exception(
                    format!(
                        "Unable to create locale \"{}\" on Loco.",
                        text(locale.as_bytes())
                    ),
                    &response,
                ));
            }

            response.cancel();
        }

        Ok(())
    }

    /// `getLocales()`: the codes of Loco's locales, with `_` for `-`.
    fn get_locales(&self) -> Result<Vec<PhpString>> {
        let response = self.request("GET", b"locales", PhpArray::new())?;

        if response.get_status_code().map_err(|e| client_error(&e))? != 200 {
            return Err(provider_exception(
                "Unable to get locales on Loco.".to_owned(),
                &response,
            ));
        }

        let content = response.to_array(true).map_err(|e| client_error(&e))?;
        Ok(content
            .values()
            .map(|locale| {
                let code = locale
                    .as_array()
                    .and_then(|locale| locale.get(&Key::from("code")))
                    .map_or_else(PhpString::default, string);
                let code: Vec<u8> = code
                    .as_bytes()
                    .iter()
                    .map(|byte| if *byte == b'-' { b'_' } else { *byte })
                    .collect();
                PhpString::from(code)
            })
            .collect())
    }

    /// The domains by filter that `read($domains, …)` reads: a domain
    /// without a filter filters on itself.
    fn filters(domains: &PhpArray) -> Vec<(PhpString, PhpString)> {
        let all = matches!(
            (domains.len(), domains.get(&Key::Int(0))),
            (1, Some(Value::String(domain))) if domain.as_bytes() == b"*"
        );
        if domains.is_empty() || all {
            trigger_deprecation(
                b"symfony/loco-translation-provider",
                b"8.2",
                format!("Passing no domains or \"*\" to \"{CLASS}::read\" is deprecated, configure your loco provider domains as an associative array with an empty string key and \"*\" as value.").as_bytes(),
            );

            return vec![("".into(), "*".into())];
        }

        let mut filters = PhpArray::new();
        for (filter, domain) in domains.iter() {
            let filter = match filter {
                Key::Int(_) => Key::from_bytes(string(domain).as_bytes()),
                Key::Str(_) => filter.clone(),
            };
            filters.insert(filter, domain.clone());
        }
        filters
            .iter()
            .map(|(filter, domain)| (key_string(filter), string(domain)))
            .collect()
    }

    /// The requests of `read()`, with what each is for.
    fn read_requests(
        &self,
        filters: &[(PhpString, PhpString)],
        locales: &[PhpString],
    ) -> Result<Vec<(Response, ReadRequest)>> {
        let mut responses = Vec::new();
        for locale in locales {
            let previous_catalogue = match &self.translator_bag {
                Some(bag) => Some(
                    bag.get_catalogue(Some(&text(locale.as_bytes())))
                        .map_err(|e| translation_error(&e))?,
                ),
                None => None,
            };

            for (filter, domain) in filters {
                let mut url = b"export/locale/".to_vec();
                url.extend(rawurlencode(locale.as_bytes()));
                url.extend_from_slice(b".xlf");
                let status = self
                    .restrict_to_status
                    .as_deref()
                    .unwrap_or("translated,blank-translation");
                let query = array([
                    ("filter", Value::String(filter.clone())),
                    ("status", Value::from(status)),
                ]);
                let last_modified = previous_catalogue
                    .as_ref()
                    .map_or(Value::Null, |catalogue| {
                        catalogue.get_catalogue_metadata(b"last-modified", domain.as_bytes())
                    });
                let options = array([
                    ("query", Value::Array(query)),
                    (
                        "headers",
                        Value::Array(array([("If-Modified-Since", last_modified)])),
                    ),
                ]);
                responses.push((
                    self.request("GET", &url, options)?,
                    ReadRequest {
                        locale: locale.clone(),
                        filter: filter.clone(),
                        domain: domain.clone(),
                        previous_catalogue: previous_catalogue.clone(),
                    },
                ));
            }
        }

        Ok(responses)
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
        responses: &[(Response, ReadRequest)],
        translator_bag: &TranslatorBag,
    ) -> Result<()> {
        let ReadRequest {
            locale,
            domain,
            previous_catalogue,
            ..
        } = request;
        let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
        if status_code == 404 {
            self.logger.warning(
                &format!(
                    "Locale \"{}\" does not exist in your Loco project.",
                    text(locale.as_bytes())
                ),
                Vec::new(),
            );

            for (locale_response, other) in responses {
                if other.locale == *locale {
                    locale_response.cancel();
                }
            }

            return Ok(());
        }

        if status_code == 304 {
            self.logger.info(
                &format!(
                    "No modifications found in Loco for locale \"{}\" and domain \"{}\".",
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
            filter,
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
                &Self::retrieve_key_from_id(key_string(key).as_bytes(), filter.as_bytes()),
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
        self.create_missing_locales(translator_bag)?;

        // (locale, domain) by response.
        let mut responses: Vec<(Response, (PhpString, PhpString))> = Vec::new();
        for catalogue in translator_bag.get_catalogues() {
            let locale = catalogue.get_locale();

            for (domain, messages) in catalogue.all(None).iter() {
                let domain = key_string(domain);
                let reindexed = MessageCatalogue::new(locale.clone(), PhpArray::new());
                for (key, message) in messages.as_array().into_iter().flat_map(PhpArray::iter) {
                    let mut id = domain.as_bytes().to_vec();
                    id.extend_from_slice(b"__");
                    id.extend_from_slice(key_string(key).as_bytes());
                    reindexed.set(&id, string(message).as_bytes(), domain.as_bytes());
                }

                let content = self
                    .dumper
                    .format_catalogue(
                        &reindexed,
                        domain.as_bytes(),
                        &array([("default_locale", Value::String(locale.clone()))]),
                    )
                    .map_err(|e| translation_error(&e))?;
                let query = array([
                    ("locale", Value::String(locale.clone())),
                    ("tag-new", Value::String(domain.clone())),
                ]);
                let options = array([
                    ("body", Value::string(content)),
                    ("query", Value::Array(query)),
                ]);
                responses.push((
                    self.request("POST", b"import/xlf", options)?,
                    (locale.clone(), domain),
                ));
            }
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

            let Some((locale, domain)) = find(&responses, &response) else {
                continue;
            };
            let message = format!(
                "Unable to import domain \"{}\" for locale \"{}\" to Loco",
                text(domain.as_bytes()),
                text(locale.as_bytes())
            );
            let content = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!("{message}: \"{}\".", text(content.as_bytes())),
                Vec::new(),
            );

            if response.get_status_code().map_err(|e| client_error(&e))? >= 500 {
                return Err(provider_exception(format!("{message}."), &response));
            }
        }

        Ok(())
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>> {
        let filters = Self::filters(domains);
        let locales: Vec<PhpString> = if locales.is_empty() {
            self.get_locales()?
        } else {
            locales.values().map(string).collect()
        };
        let translator_bag = TranslatorBag::new();
        let responses = self.read_requests(&filters, &locales)?;

        let handles = responses.iter().map(|(r, _)| Arc::clone(r)).collect();
        for item in self.client.stream(handles, None) {
            let (response, chunk) = item.map_err(|e| client_error(&e))?;
            if response.get_info(Some("canceled")).is_truthy() {
                continue;
            }
            let Some(request) = find(&responses, &response) else {
                continue;
            };

            if chunk.is_first().map_err(|e| client_error(&e))? {
                self.read_first(&response, request, &responses, &translator_bag)?;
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
