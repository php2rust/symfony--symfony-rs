//! Port of Symfony\Component\Translation\Bridge\PoEditor\PoEditorProvider.php.
//!
//! In `POEditor`, terms are Symfony's translation keys, translations are
//! the translated messages, and context fields are the translation domains.
//! Its API always answers with status code 200, also after a failure: the
//! code of the JSON answer says the result.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/po-editor-translation-provider PoEditorProvider.php

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_log::LoggerInterface;
use symfony_http_client::shared::ResponseValue;
use symfony_http_client::{HttpClientInterface, Response};
use symfony_translation::exception::{Class, Error, ProviderException};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::provider::ProviderInterface;
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `PoEditorProvider::class`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\PoEditor\\PoEditorProvider";

/// `final class PoEditorProvider implements ProviderInterface`.
pub struct PoEditorProvider {
    client: Arc<dyn HttpClientInterface>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    default_locale: String,
    endpoint: String,
}

impl fmt::Debug for PoEditorProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PoEditorProvider")
            .field("default_locale", &self.default_locale)
            .field("endpoint", &self.endpoint)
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

/// `new ProviderException($message, $response)`.
fn provider_exception(message: String, response: &Response) -> Thrown {
    ProviderException::new(message, ResponseValue::object(Arc::clone(response)), 0).to_thrown()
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

fn object(entries: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    Value::Array(array)
}

fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// `json_encode($value)`: `false` for a value that JSON cannot hold.
fn json_encode(value: &Value) -> Value {
    php2rs_compatibility_tools::value::json::encode(value, 0, 512)
        .ok()
        .and_then(|encoded| encoded.json)
        .map_or(Value::Bool(false), Value::from)
}

/// The messages of a catalogue: each one's domain, id and text.
fn messages(all: &PhpArray) -> impl Iterator<Item = (&Key, &Key, &Value)> {
    all.iter().flat_map(|(domain, messages)| {
        messages
            .as_array()
            .into_iter()
            .flat_map(move |messages| messages.iter().map(move |(id, m)| (domain, id, m)))
    })
}

/// `getPoEditorLocale($locale, $languages)`.
///
/// `POEditor` spells most of its codes in lower case, "pt-br", but not all
/// of them, "zh-Hans". The project's own list is therefore the reference,
/// and lower case is the fallback for a language that is not in the
/// project yet.
fn get_po_editor_locale(locale: &[u8], languages: &[PhpString]) -> PhpString {
    let code: Vec<u8> = locale
        .iter()
        .map(|b| if *b == b'_' { b'-' } else { *b })
        .collect();

    languages
        .iter()
        .find(|language| code.eq_ignore_ascii_case(language.as_bytes()))
        .cloned()
        .unwrap_or_else(|| PhpString::from(code.to_ascii_lowercase()))
}

/// `getSymfonyLocale($code)`.
fn get_symfony_locale(code: &[u8]) -> Vec<u8> {
    let code = code.to_ascii_lowercase();
    let subtags: Vec<Vec<u8>> = code
        .split(|b| *b == b'-')
        .enumerate()
        .map(|(i, subtag)| {
            let mut subtag = subtag.to_vec();
            match subtag.len() {
                2 if i > 0 => subtag.make_ascii_uppercase(),
                4 if i > 0 => subtag[..1].make_ascii_uppercase(),
                _ => {}
            }
            subtag
        })
        .collect();

    subtags.join(&b'_')
}

impl PoEditorProvider {
    /// `new PoEditorProvider($client, $loader, $logger, $defaultLocale,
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

    /// `$this->client->request('POST', $url, ['body' => $body])`.
    fn post(&self, url: &str, body: Vec<(&str, Value)>) -> Result<Response> {
        let mut options = PhpArray::new();
        options.insert("body", object(body));
        self.client
            .request("POST", url.as_bytes(), options)
            .map_err(|e| client_error(&e))
    }

    fn status(response: &Response) -> Result<i64> {
        response.get_status_code().map_err(|e| client_error(&e))
    }

    fn content(response: &Response) -> Result<PhpString> {
        response
            .get_content(false)
            .map(|content| PhpString::from(content.as_bytes()))
            .map_err(|e| client_error(&e))
    }

    fn to_array(response: &Response) -> Result<Value> {
        response
            .to_array(false)
            .map(Value::Array)
            .map_err(|e| client_error(&e))
    }

    /// `200 === $response->getStatusCode() && '200' === (string)
    /// $response->toArray(false)['response']['code']`.
    fn succeeded(response: &Response) -> Result<bool> {
        Ok(Self::status(response)? == 200
            && string(at(at(&Self::to_array(response)?, "response"), "code")).as_bytes() == b"200")
    }

    /// The `ProviderException` `"$message: \"$content\"."` for a failed
    /// response.
    fn check(message: &str, response: &Response) -> Result<()> {
        if Self::succeeded(response)? {
            return Ok(());
        }

        Err(provider_exception(
            format!(
                "{message}: \"{}\".",
                text(Self::content(response)?.as_bytes())
            ),
            response,
        ))
    }

    fn log_error(&self, message: &str) {
        self.logger.error(message, Vec::new());
    }

    fn add_terms(&self, terms: Vec<Value>) -> Result<()> {
        let response = self.post("terms/add", vec![("data", json_encode(&list(terms)))])?;

        if !Self::succeeded(&response)? {
            return Err(provider_exception(
                format!(
                    "Unable to add new translation keys to POEditor: (status code: \"{}\") \"{}\".",
                    Self::status(&response)?,
                    text(Self::content(&response)?.as_bytes())
                ),
                &response,
            ));
        }

        Ok(())
    }

    fn add_translations(
        &self,
        translations_per_locale: Vec<(PhpString, Vec<Value>)>,
    ) -> Result<()> {
        let mut responses = Vec::new();

        for (locale, translations) in translations_per_locale {
            responses.push(self.post(
                "translations/add",
                vec![
                    ("language", Value::String(locale)),
                    ("data", json_encode(&list(translations))),
                ],
            )?);
        }

        for response in &responses {
            if !Self::succeeded(response)? {
                self.log_error(&format!(
                    "Unable to add translation messages to POEditor: \"{}\".",
                    text(Self::content(response)?.as_bytes())
                ));
            }
        }

        Ok(())
    }

    fn delete_terms(&self, ids: Vec<Value>) -> Result<()> {
        let response = self.post("terms/delete", vec![("data", json_encode(&list(ids)))])?;

        Self::check("Unable to delete translation keys on POEditor", &response)
    }

    /// `getDomains()`: `POEditor` has no endpoint listing the tags, so they
    /// are read from the terms.
    fn get_domains(&self) -> Result<Vec<PhpString>> {
        let response = self.post("terms/list", Vec::new())?;
        Self::check("Unable to list the translation keys on POEditor", &response)?;

        let answer = Self::to_array(&response)?;
        let mut domains: Vec<PhpString> = Vec::new();
        if let Some(terms) = at(at(&answer, "result"), "terms").as_array() {
            for tags in terms
                .values()
                .filter_map(|term| at(term, "tags").as_array())
            {
                for tag in tags.values().map(string) {
                    if !domains.contains(&tag) {
                        domains.push(tag);
                    }
                }
            }
        }

        Ok(domains)
    }

    /// `getLanguages()`: the language codes of the project, in `POEditor`'s
    /// own spelling.
    fn get_languages(&self) -> Result<Vec<PhpString>> {
        let response = self.post("languages/list", Vec::new())?;
        Self::check("Unable to list the languages on POEditor", &response)?;

        let answer = Self::to_array(&response)?;
        Ok(at(at(&answer, "result"), "languages")
            .as_array()
            .into_iter()
            .flat_map(PhpArray::values)
            .filter_map(|language| language.as_array()?.get(&Key::from("code")))
            .map(string)
            .collect())
    }

    /// `addMissingLanguages($translatorBag)`: adding a language `POEditor`
    /// already knows about fails, so only the missing ones are sent. Gives
    /// the language codes of the project, the added ones included.
    fn add_missing_languages(
        &self,
        translator_bag: &dyn TranslatorBagInterface,
    ) -> Result<Vec<PhpString>> {
        let mut languages = self.get_languages()?;
        let mut responses = Vec::new();

        for catalogue in translator_bag.get_catalogues() {
            let language = get_po_editor_locale(catalogue.get_locale().as_bytes(), &languages);
            if !languages.contains(&language) {
                languages.push(language.clone());
                let response = self.post(
                    "languages/add",
                    vec![("language", Value::String(language.clone()))],
                )?;
                responses.push((language, response));
            }
        }

        for (language, response) in &responses {
            if !Self::succeeded(response)? {
                self.log_error(&format!(
                    "Unable to add the \"{}\" language to POEditor: \"{}\".",
                    text(language.as_bytes()),
                    text(Self::content(response)?.as_bytes())
                ));
            }
        }

        Ok(languages)
    }

    /// Starts one export for each locale and domain: the responses with
    /// their locale and domain.
    fn export(
        &self,
        locales: &PhpArray,
        domains: &[PhpString],
    ) -> Result<Vec<(Response, PhpString, PhpString)>> {
        let mut responses = Vec::new();
        for (locale, language) in locales.iter() {
            for domain in domains {
                let response = self.post(
                    "projects/export",
                    vec![
                        ("language", language.clone()),
                        ("type", Value::from("xlf")),
                        (
                            "filters",
                            json_encode(&list(vec![Value::from("translated")])),
                        ),
                        (
                            "tags",
                            json_encode(&list(vec![Value::String(domain.clone())])),
                        ),
                    ],
                )?;
                responses.push((response, key_string(locale), domain.clone()));
            }
        }

        Ok(responses)
    }
}

impl ProviderInterface for PoEditorProvider {
    fn class(&self) -> &str {
        CLASS
    }

    fn to_php_string(&self) -> PhpString {
        format!("poeditor://{}", self.endpoint).into()
    }

    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let languages = self.add_missing_languages(translator_bag)?;

        let default_catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(|e| translation_error(&e))?;

        let terms = messages(&default_catalogue.all(None))
            .map(|(domain, id, _)| {
                object(vec![
                    ("term", key_value(id)),
                    ("reference", key_value(id)),
                    // tags field is mandatory to export all translations in read method.
                    ("tags", list(vec![key_value(domain)])),
                    ("context", key_value(domain)),
                ])
            })
            .collect();
        self.add_terms(terms)?;

        let mut translations_to_add: Vec<(PhpString, Vec<Value>)> = Vec::new();
        for catalogue in translator_bag.get_catalogues() {
            let language = get_po_editor_locale(catalogue.get_locale().as_bytes(), &languages);
            let translations: Vec<Value> = messages(&catalogue.all(None))
                .map(|(domain, id, message)| {
                    object(vec![
                        ("term", key_value(id)),
                        ("context", key_value(domain)),
                        ("translation", object(vec![("content", message.clone())])),
                    ])
                })
                .collect();
            if translations.is_empty() {
                continue;
            }
            match translations_to_add.iter_mut().find(|(l, _)| *l == language) {
                Some((_, added)) => added.extend(translations),
                None => translations_to_add.push((language, translations)),
            }
        }

        self.add_translations(translations_to_add)
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>> {
        let domains = if domains.is_empty() {
            self.get_domains()?
        } else {
            domains.values().map(string).collect()
        };
        let languages = self.get_languages()?;
        // The POEditor language of each locale to read.
        let locales: PhpArray = if locales.is_empty() {
            languages
                .iter()
                .map(|language| {
                    (
                        Key::from_bytes(&get_symfony_locale(language.as_bytes())),
                        Value::String(language.clone()),
                    )
                })
                .collect()
        } else {
            locales
                .values()
                .map(string)
                .map(|locale| {
                    (
                        Key::from_bytes(locale.as_bytes()),
                        Value::String(get_po_editor_locale(locale.as_bytes(), &languages)),
                    )
                })
                .collect()
        };

        let translator_bag = TranslatorBag::new();
        let mut download_responses = Vec::new();

        for (response, locale, domain) in self.export(&locales, &domains)? {
            let response_content = Self::to_array(&response)?;

            if !Self::succeeded(&response)? {
                self.log_error(&format!(
                    "Unable to read the POEditor response: {}",
                    text(Self::content(&response)?.as_bytes())
                ));
                continue;
            }

            let file_url = string(at(at(&response_content, "result"), "url"));
            let response = self
                .client
                .request("GET", file_url.as_bytes(), PhpArray::new())
                .map_err(|e| client_error(&e))?;
            download_responses.push((response, locale, domain, file_url));
        }

        for (response, locale, domain, file_url) in download_responses {
            let response_content = Self::content(&response)?;

            if Self::status(&response)? != 200 {
                self.log_error(&format!(
                    "Unable to download the POEditor exported file: {}",
                    text(response_content.as_bytes())
                ));
                continue;
            }

            if matches!(response_content.as_bytes(), b"" | b"0") {
                self.log_error(&format!(
                    "The exported file \"{}\" from POEditor is empty.",
                    text(file_url.as_bytes())
                ));
                continue;
            }

            if !response_content.as_bytes().starts_with(b"<?xml") {
                return Err(Error::new(
                    Class::InvalidResource,
                    format!(
                        "POEditor did not return XLIFF content for locale \"{}\" and domain \"{}\".",
                        text(locale.as_bytes()),
                        text(domain.as_bytes())
                    ),
                )
                .to_thrown());
            }

            let catalogue = self
                .loader
                .load(
                    response_content.as_bytes(),
                    locale.as_bytes(),
                    domain.as_bytes(),
                )
                .map_err(|e| translation_error(&e))?;
            translator_bag
                .add_catalogue(catalogue)
                .map_err(|e| translation_error(&e))?;
        }

        Ok(Arc::new(translator_bag))
    }

    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let mut deleted = HashSet::new();
        let mut terms_to_delete = Vec::new();

        for catalogue in translator_bag.get_catalogues() {
            for (domain, id, _) in messages(&catalogue.all(None)) {
                let term = (domain.clone(), id.clone());
                if !deleted.insert(term) {
                    continue;
                }

                terms_to_delete.push(object(vec![
                    ("term", key_value(id)),
                    ("context", key_value(domain)),
                ]));
            }
        }

        self.delete_terms(terms_to_delete)
    }
}
