//! Port of Symfony\Component\Translation\Bridge\Crowdin\CrowdinProvider.php.
//!
//! In Crowdin, file names are Symfony's translation domains, identifiers
//! are the translation keys and translations are the translated messages.
//!
//! The wait for the imports polls each second, as PHP's `sleep(1)`, for
//! at most 300 seconds.
//!
//! `$projectId` is optional until 9.0: without it, the client's base URI is
//! the one of the project.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/crowdin-translation-provider CrowdinProvider.php

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_log::LoggerInterface;
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_http_client::shared::ResponseValue;
use symfony_http_client::{HttpClientInterface, Response};
use symfony_translation::dumper::{FileDumper, XliffFileDumper};
use symfony_translation::exception::{Class, Error, ProviderException};
use symfony_translation::loader::LoaderInterface;
use symfony_translation::message_catalogue::MessageCatalogue;
use symfony_translation::provider::ProviderInterface;
use symfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};

/// `CrowdinProvider::class`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\Bridge\\Crowdin\\CrowdinProvider";

const PROVIDER_EXCEPTION: &str = "Symfony\\Component\\Translation\\Exception\\ProviderException";

const IMPORT_POLL_TIMEOUT_SECONDS: u64 = 300;

/// `final class CrowdinProvider implements ProviderInterface`.
pub struct CrowdinProvider {
    client: Arc<dyn HttpClientInterface>,
    loader: Arc<dyn LoaderInterface>,
    logger: Arc<dyn LoggerInterface>,
    xliff_file_dumper: XliffFileDumper,
    default_locale: String,
    endpoint: String,
    project_id: Option<String>,
}

impl fmt::Debug for CrowdinProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CrowdinProvider")
            .field("default_locale", &self.default_locale)
            .field("endpoint", &self.endpoint)
            .field("project_id", &self.project_id)
            .finish_non_exhaustive()
    }
}

type Result<T> = std::result::Result<T, Thrown>;

/// What `getLanguageIds()` gives.
struct Languages {
    /// The language ids by locale.
    ids: PhpArray,
    source: Value,
    /// The target language ids as the project spells them.
    targets: PhpArray,
}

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

/// `(int) $value`, as an `int` parameter takes it.
fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        Value::Bool(b) => i64::from(*b),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "PHP's (int) of a float truncates"
        )]
        Value::Float(f) => *f as i64,
        other => text(string(other).as_bytes()).trim().parse().unwrap_or(0),
    }
}

/// `$array[$key]`, `null` when missing or not an array.
fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value
        .as_array()
        .and_then(|array| array.get(&Key::from(key)))
        .unwrap_or(&Value::Null)
}

/// `$response->toArray()['data']`.
fn data(response: &Response) -> Result<Value> {
    let array = response.to_array(true).map_err(|e| client_error(&e))?;
    Ok(array.get(&Key::from("data")).cloned().unwrap_or_default())
}

/// `str_replace('-', '_', $id)`, as an array key.
fn locale_key(id: &Value) -> Key {
    let locale: Vec<u8> = string(id)
        .as_bytes()
        .iter()
        .map(|b| if *b == b'-' { b'_' } else { *b })
        .collect();
    Key::from_bytes(&locale)
}

/// `isset($array[$key])`, with the value.
fn set<'a>(array: &'a PhpArray, key: &[u8]) -> Option<&'a Value> {
    array
        .get(&Key::from_bytes(key))
        .filter(|value| !matches!(value, Value::Null))
}

/// An array key as a string.
fn key_string(key: &Key) -> PhpString {
    match key {
        Key::Int(i) => PhpString::from(i.to_string()),
        Key::Str(s) => s.clone(),
    }
}

/// `$domain.'.xlf'`.
fn file_name(domain: &[u8]) -> Vec<u8> {
    let mut name = domain.to_vec();
    name.extend_from_slice(b".xlf");
    name
}

/// `$fileIds[$domain] ?? null`, when it is truthy.
fn file_id(file_ids: &PhpArray, domain: &[u8]) -> Option<i64> {
    set(file_ids, domain).filter(|id| id.is_truthy()).map(int)
}

/// `array_replace($a, $b)`.
fn array_replace(mut a: PhpArray, b: &PhpArray) -> PhpArray {
    for (key, value) in b.iter() {
        a.insert(key.clone(), value.clone());
    }
    a
}

/// `array_diff_key($a, $b)`: the entries of `$a` whose key is not in `$b`.
fn array_diff_key(a: &PhpArray, b: &PhpArray) -> PhpArray {
    a.iter()
        .filter(|(key, _)| !b.contains_key(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// `[$domain => $messages]`.
fn domain_messages(domain: &[u8], messages: PhpArray) -> PhpArray {
    let mut array = PhpArray::new();
    array.insert(Key::from_bytes(domain), Value::Array(messages));
    array
}

/// `['json' => $json]`.
fn json(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut json = PhpArray::new();
    for (key, value) in entries {
        json.insert(key, value);
    }
    let mut options = PhpArray::new();
    options.insert("json", Value::Array(json));
    options
}

impl CrowdinProvider {
    /// `new CrowdinProvider($client, $loader, $logger, $xliffFileDumper,
    /// $defaultLocale, $endpoint, $projectId)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        loader: Arc<dyn LoaderInterface>,
        logger: Arc<dyn LoggerInterface>,
        xliff_file_dumper: XliffFileDumper,
        default_locale: &str,
        endpoint: &str,
        project_id: &str,
    ) -> Self {
        Self {
            client,
            loader,
            logger,
            xliff_file_dumper,
            default_locale: default_locale.to_owned(),
            endpoint: endpoint.to_owned(),
            project_id: Some(project_id.to_owned()).filter(|id| !id.is_empty() && id != "0"),
        }
    }

    /// The deprecated form without `$projectId`: the base URI of `$client`
    /// is then `https://<endpoint>/api/v2/projects/<project id>/`.
    pub fn without_project_id(
        client: Arc<dyn HttpClientInterface>,
        loader: Arc<dyn LoaderInterface>,
        logger: Arc<dyn LoggerInterface>,
        xliff_file_dumper: XliffFileDumper,
        default_locale: &str,
        endpoint: &str,
    ) -> Self {
        trigger_deprecation(
            b"symfony/crowdin-translation-provider",
            b"8.2",
            format!("The \"{CLASS}::__construct()\" method will have a new \"string $projectId\" argument in version 9.0, not defining it is deprecated.").as_bytes(),
        );

        Self::new(
            client,
            loader,
            logger,
            xliff_file_dumper,
            default_locale,
            endpoint,
            "",
        )
    }

    /// `getProjectEndpoint($endpoint)`.
    fn project_endpoint(&self, endpoint: &str) -> String {
        match &self.project_id {
            Some(project_id) => format!("projects/{project_id}/{endpoint}")
                .trim_end_matches('/')
                .to_owned(),
            None => endpoint.to_owned(),
        }
    }

    /// `$endpoint` beside the projects.
    fn root_endpoint(&self, endpoint: &str) -> String {
        let up = if self.project_id.is_some() {
            ""
        } else {
            "../../"
        };
        format!("{up}{endpoint}")
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        self.client
            .request(method, url, options)
            .map_err(|e| client_error(&e))
    }

    /// `$this->xliffFileDumper->formatCatalogue($catalogue, $domain,
    /// ['default_locale' => $this->defaultLocale])`.
    fn format_catalogue(&self, catalogue: &MessageCatalogue, domain: &[u8]) -> Result<Vec<u8>> {
        let mut options = PhpArray::new();
        options.insert("default_locale", Value::from(self.default_locale.as_str()));
        self.xliff_file_dumper
            .format_catalogue(catalogue, domain, &options)
            .map_err(|e| translation_error(&e))
    }

    /// The XLIFF source file of `$fileId`, read by the loader.
    fn load_source_file(&self, file_id: i64, domain: &[u8]) -> Result<MessageCatalogue> {
        let source_file_info = self.download_source_file(file_id)?;
        let url = string(at(&data(&source_file_info)?, "url"));
        let source_file = self.request("GET", url.as_bytes(), PhpArray::new())?;
        let content = source_file
            .get_content(true)
            .map_err(|e| client_error(&e))?;

        if !content.as_bytes().starts_with(b"<?xml") {
            return Err(Error::new(
                Class::InvalidResource,
                format!(
                    "Crowdin did not return XLIFF content for locale \"{}\" and domain \"{}\".",
                    self.default_locale,
                    text(domain)
                ),
            )
            .to_thrown());
        }

        self.loader
            .load(content.as_bytes(), self.default_locale.as_bytes(), domain)
            .map_err(|e| translation_error(&e))
    }

    fn wait_for_import_completion(&self, responses: Vec<Response>) -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(IMPORT_POLL_TIMEOUT_SECONDS);
        let mut responses = responses;

        while !responses.is_empty() {
            let mut remaining = Vec::new();
            for response in responses {
                let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
                if status_code != 202 {
                    let content = response.get_content(false).map_err(|e| client_error(&e))?;
                    self.logger.error(
                        &format!(
                            "Unable to upload translations to Crowdin: \"{}\".",
                            text(content.as_bytes())
                        ),
                        Vec::new(),
                    );

                    if status_code == 429 || status_code >= 500 {
                        return Err(provider_exception(
                            "Unable to upload translations to Crowdin.".to_owned(),
                            &response,
                        ));
                    }

                    continue;
                }

                let identifier = string(at(&data(&response)?, "identifier"));
                let import_status_response =
                    self.check_import_translations_status(&text(identifier.as_bytes()))?;

                if import_status_response
                    .get_status_code()
                    .map_err(|e| client_error(&e))?
                    != 200
                {
                    let content = import_status_response
                        .get_content(false)
                        .map_err(|e| client_error(&e))?;
                    self.logger.error(
                        &format!(
                            "Unable to check import translations status: \"{}\".",
                            text(content.as_bytes())
                        ),
                        Vec::new(),
                    );

                    continue;
                }

                let import_status_data = data(&import_status_response)?;
                let status = match at(&import_status_data, "status") {
                    Value::Null => Value::from("unknown"),
                    status => status.clone(),
                };
                let status_is = |name: &str| matches!(&status, Value::String(s) if s.as_bytes() == name.as_bytes());

                if status_is("finished") {
                    continue;
                }

                if status_is("failed") {
                    let message = at(
                        at(at(&import_status_data, "attributes"), "error"),
                        "message",
                    );

                    if message.is_truthy() {
                        self.logger.error(
                            &format!(
                                "Unable to upload translations to Crowdin: \"{}\".",
                                text(string(message).as_bytes())
                            ),
                            Vec::new(),
                        );
                    } else {
                        self.logger
                            .error("Unable to upload translations to Crowdin.", Vec::new());
                    }

                    continue;
                }

                if !status_is("in_progress") && !status_is("created") {
                    self.logger.error(
                        &format!(
                            "Unable to upload translations to Crowdin: unexpected import status \"{}\".",
                            text(string(&status).as_bytes())
                        ),
                        Vec::new(),
                    );
                    continue;
                }

                remaining.push(response);
            }
            responses = remaining;

            if responses.is_empty() {
                break;
            }

            if Instant::now() >= deadline {
                return Err(provider_exception(
                    format!(
                        "Timed out after {IMPORT_POLL_TIMEOUT_SECONDS} seconds while waiting for Crowdin to finish importing translations."
                    ),
                    &responses[0],
                ));
            }

            std::thread::sleep(Duration::from_secs(1));
        }

        Ok(())
    }

    /// `addFile($domain, $content)`: the file's data, `None` when Crowdin
    /// refuses it with a status below 500.
    fn add_file(&self, domain: &[u8], content: &[u8]) -> Result<Option<Value>> {
        let storage_id = self.add_storage(domain, content)?;
        let response = self.request(
            "POST",
            self.project_endpoint("files").as_bytes(),
            json(vec![
                ("storageId", Value::Int(storage_id)),
                ("name", Value::string(file_name(domain))),
            ]),
        )?;

        let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
        if status_code != 201 {
            let body = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!(
                    "Unable to create a File in Crowdin for domain \"{}\": \"{}\".",
                    text(domain),
                    text(body.as_bytes())
                ),
                Vec::new(),
            );

            if status_code == 429 || status_code >= 500 {
                return Err(provider_exception(
                    format!(
                        "Unable to create a File in Crowdin for domain \"{}\".",
                        text(domain)
                    ),
                    &response,
                ));
            }

            return Ok(None);
        }

        Ok(Some(data(&response)?))
    }

    /// `updateFile($fileId, $domain, $content)`: the file's data, `None`
    /// when Crowdin refuses it with a status below 500.
    fn update_file(&self, file_id: i64, domain: &[u8], content: &[u8]) -> Result<Option<Value>> {
        let storage_id = self.add_storage(domain, content)?;
        let response = self.request(
            "PUT",
            self.project_endpoint(&format!("files/{file_id}"))
                .as_bytes(),
            json(vec![("storageId", Value::Int(storage_id))]),
        )?;

        let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
        if status_code != 200 {
            let body = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!(
                    "Unable to update file in Crowdin for file ID \"{file_id}\" and domain \"{}\": \"{}\".",
                    text(domain),
                    text(body.as_bytes())
                ),
                Vec::new(),
            );

            if status_code == 429 || status_code >= 500 {
                return Err(provider_exception(
                    format!(
                        "Unable to update file in Crowdin for file ID \"{file_id}\" and domain \"{}\".",
                        text(domain)
                    ),
                    &response,
                ));
            }

            return Ok(None);
        }

        Ok(Some(data(&response)?))
    }

    /// `importTranslations($fileId, $domain, $content,
    /// $languageId)`.
    fn import_translations(
        &self,
        file_id: i64,
        domain: &[u8],
        content: &[u8],
        language_id: &Value,
    ) -> Result<Response> {
        let storage_id = self.add_storage(domain, content)?;
        self.request(
            "POST",
            self.project_endpoint("translations/imports").as_bytes(),
            json(vec![
                ("storageId", Value::Int(storage_id)),
                (
                    "languageIds",
                    Value::Array(PhpArray::list([language_id.clone()])),
                ),
                ("fileId", Value::Int(file_id)),
            ]),
        )
    }

    /// `checkImportTranslationsStatus($importTranslationId)`.
    fn check_import_translations_status(&self, import_translation_id: &str) -> Result<Response> {
        let url = self.project_endpoint(&format!("translations/imports/{import_translation_id}"));
        self.request("GET", url.as_bytes(), PhpArray::new())
    }

    /// `exportProjectTranslations($languageId, $fileId)`.
    fn export_project_translations(&self, language_id: &Value, file_id: i64) -> Result<Response> {
        self.request(
            "POST",
            self.project_endpoint("translations/exports").as_bytes(),
            json(vec![
                ("targetLanguageId", language_id.clone()),
                (
                    "fileIds",
                    Value::Array(PhpArray::list([Value::Int(file_id)])),
                ),
            ]),
        )
    }

    /// `downloadSourceFile($fileId)`.
    fn download_source_file(&self, file_id: i64) -> Result<Response> {
        self.request(
            "GET",
            self.project_endpoint(&format!("files/{file_id}/download"))
                .as_bytes(),
            PhpArray::new(),
        )
    }

    /// `addStorage($domain, $content)`: the storage id.
    fn add_storage(&self, domain: &[u8], content: &[u8]) -> Result<i64> {
        let mut headers = PhpArray::new();
        headers.insert(
            "Crowdin-API-FileName",
            Value::string(php2rs_compatibility_tools::value::url::urlencode(
                &file_name(domain),
            )),
        );
        headers.insert("Content-Type", Value::from("application/octet-stream"));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("body", Value::string(content));
        let response = self.request("POST", self.root_endpoint("storages").as_bytes(), options)?;

        if response.get_status_code().map_err(|e| client_error(&e))? != 201 {
            return Err(provider_exception(
                format!(
                    "Unable to add a Storage in Crowdin for domain \"{}\".",
                    text(domain)
                ),
                &response,
            ));
        }

        Ok(int(at(&data(&response)?, "id")))
    }

    /// `getFileIds()`: the ids of the XLIFF files by domain.
    fn get_file_ids(&self) -> Result<PhpArray> {
        let url = self.project_endpoint("files");
        let mut file_ids = PhpArray::new();
        let mut offset = 0;
        loop {
            let mut options = PhpArray::new();
            if offset != 0 {
                let mut query = PhpArray::new();
                query.insert("limit", Value::Int(500));
                query.insert("offset", Value::Int(offset));
                options.insert("query", Value::Array(query));
            }
            let response = self.request("GET", url.as_bytes(), options)?;

            if response.get_status_code().map_err(|e| client_error(&e))? != 200 {
                return Err(provider_exception(
                    "Unable to list Crowdin files.".to_owned(),
                    &response,
                ));
            }

            let page = Value::Array(response.to_array(true).map_err(|e| client_error(&e))?);
            let files = list(at(&page, "data"));
            for file in files.values() {
                let file = at(file, "data");
                if let Some(domain) = string(at(file, "name")).as_bytes().strip_suffix(b".xlf") {
                    file_ids.insert(Key::from_bytes(domain), at(file, "id").clone());
                }
            }

            let count = i64::try_from(files.len()).unwrap_or(i64::MAX);
            offset += count;
            let is_full = matches!(at(at(&page, "pagination"), "limit"), Value::Int(limit) if *limit == count);
            if count == 0 || !is_full {
                return Ok(file_ids);
            }
        }
    }

    /// `getLanguageIds()`.
    fn get_languages(&self) -> Result<Languages> {
        let url = self.project_endpoint("");
        let response = self.request("GET", url.as_bytes(), PhpArray::new())?;

        if response.get_status_code().map_err(|e| client_error(&e))? != 200 {
            return Err(provider_exception(
                "Unable to get project settings.".to_owned(),
                &response,
            ));
        }

        let project_info = data(&response)?;
        let source = at(&project_info, "sourceLanguageId").clone();
        let targets = list(at(&project_info, "targetLanguageIds"));
        let mut ids: PhpArray = std::iter::once(&source)
            .chain(targets.values())
            .map(|id| (locale_key(id), id.clone()))
            .collect();

        if let Some(language_mapping) = at(&project_info, "languageMapping").as_array() {
            for (language_id, mapping) in language_mapping.iter() {
                let language_id = key_string(language_id);
                match at(mapping, "locale") {
                    Value::Null => self.logger.warning(
                        &format!(
                            "Ignored \"{}\" mapping because it has no \"locale\" placeholder.",
                            text(language_id.as_bytes())
                        ),
                        Vec::new(),
                    ),
                    // a language keeps its ID as an alias, so both spellings are accepted
                    locale => {
                        ids.insert(locale_key(locale), Value::String(language_id));
                    }
                }
            }
        } else {
            self.logger.warning(
                "API key does not allow to access language mapping.",
                Vec::new(),
            );
        }

        Ok(Languages {
            ids,
            source,
            targets,
        })
    }

    /// `addMissingLanguages($translatorBag, $languageIds,
    /// $targetLanguageIds)`: adds the locales of the bag that the project
    /// does not have as target languages yet; the language ids by locale,
    /// with the added ones.
    ///
    /// Editing a project requires a token with a read and write
    /// `project.settings` scope. A narrower token cannot add anything: the
    /// failure is logged, and `write()` then skips those locales. A locale
    /// Crowdin does not know is left out, so that the other ones are still
    /// added.
    fn add_missing_languages(
        &self,
        translator_bag: &dyn TranslatorBagInterface,
        languages: &Languages,
    ) -> Result<PhpArray> {
        let mut language_ids = languages.ids.clone();
        let missing_locales: Vec<PhpString> = translator_bag
            .get_catalogues()
            .iter()
            .map(MessageCatalogue::get_locale)
            .filter(|locale| {
                locale.as_bytes() != self.default_locale.as_bytes()
                    && set(&language_ids, locale.as_bytes()).is_none()
            })
            .collect();

        if missing_locales.is_empty() {
            return Ok(language_ids);
        }

        let supported_language_ids = self.get_supported_language_ids()?;
        let mut known_language_ids = PhpArray::new();
        let mut new_language_ids = PhpArray::new();

        for locale in &missing_locales {
            let Some(language_id) =
                set(&supported_language_ids, locale.as_bytes()).filter(|id| id.is_truthy())
            else {
                continue;
            };

            let known = language_ids.values().any(|id| id.identical(language_id));
            let ids = if known {
                &mut known_language_ids
            } else {
                &mut new_language_ids
            };
            ids.insert(Key::from_bytes(locale.as_bytes()), language_id.clone());
        }

        language_ids.union(&known_language_ids);
        if new_language_ids.is_empty() {
            return Ok(language_ids);
        }

        let mut target_language_ids: Vec<Value> = languages.targets.values().cloned().collect();
        let first_new = target_language_ids.len();
        for id in new_language_ids.values() {
            if !target_language_ids[first_new..]
                .iter()
                .any(|other| other.identical(id))
            {
                target_language_ids.push(id.clone());
            }
        }
        let mut operation = PhpArray::new();
        operation.insert("op", Value::from("replace"));
        operation.insert("path", Value::from("/targetLanguageIds"));
        operation.insert("value", Value::Array(PhpArray::list(target_language_ids)));
        let mut options = PhpArray::new();
        options.insert(
            "json",
            Value::Array(PhpArray::list([Value::Array(operation)])),
        );
        let url = self.project_endpoint("");
        let response = self.request("PATCH", url.as_bytes(), options)?;

        let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
        if status_code != 200 {
            let locales: Vec<String> = new_language_ids
                .keys()
                .map(|locale| text(key_string(locale).as_bytes()))
                .collect();
            let content = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!(
                    "Unable to add the \"{}\" locale(s) to the Crowdin project: \"{}\".",
                    locales.join("\", \""),
                    text(content.as_bytes())
                ),
                Vec::new(),
            );

            if status_code == 429 || status_code >= 500 {
                return Err(provider_exception(
                    "Unable to add the missing locales to the Crowdin project.".to_owned(),
                    &response,
                ));
            }

            return Ok(language_ids);
        }

        language_ids.union(&new_language_ids);
        Ok(language_ids)
    }

    /// `getSupportedLanguageIds()`: the ids of the languages Crowdin
    /// supports, by their id and by their locale, both written with
    /// underscores.
    fn get_supported_language_ids(&self) -> Result<PhpArray> {
        // Crowdin supports a few hundred languages and caps a page at 500 of them
        let mut query = PhpArray::new();
        query.insert("limit", Value::Int(500));
        let mut options = PhpArray::new();
        options.insert("query", Value::Array(query));
        let url = self.root_endpoint("languages");
        let response = self.request("GET", url.as_bytes(), options)?;

        let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
        if status_code != 200 {
            let content = response.get_content(false).map_err(|e| client_error(&e))?;
            self.logger.error(
                &format!(
                    "Unable to list the languages Crowdin supports: \"{}\".",
                    text(content.as_bytes())
                ),
                Vec::new(),
            );

            if status_code == 429 || status_code >= 500 {
                return Err(provider_exception(
                    "Unable to list the languages Crowdin supports.".to_owned(),
                    &response,
                ));
            }

            return Ok(PhpArray::new());
        }

        let mut language_ids = PhpArray::new();
        for language in list(&data(&response)?).values() {
            let language = at(language, "data");
            let id = Value::String(string(at(language, "id")));

            // several languages can share a locale, so an exact ID match wins:
            // "en_US" is the "en-US" language, not the "en" one
            let locale = locale_key(at(language, "locale"));
            if language_ids.get(&locale).is_none() {
                language_ids.insert(locale, id.clone());
            }
            language_ids.insert(locale_key(&id), id);
        }

        Ok(language_ids)
    }

    /// The locales that `read($domains, $locales)` reads, with their
    /// language ids: all the project's locales when none is given.
    fn languages_to_read<'a>(
        &self,
        ids: &'a PhpArray,
        locales: &PhpArray,
    ) -> Vec<(PhpString, &'a Value)> {
        let locales: Vec<PhpString> = if locales.is_empty() {
            // one locale per language, the mapped one when there is a mapping
            let mut locales = PhpArray::new();
            for (locale, id) in ids.iter() {
                locales.insert(
                    Key::from_bytes(string(id).as_bytes()),
                    Value::String(key_string(locale)),
                );
            }
            locales.values().map(string).collect()
        } else {
            locales.values().map(string).collect()
        };
        let mut languages = Vec::new();
        for locale in locales {
            match set(ids, locale.as_bytes()) {
                Some(language_id) => languages.push((locale, language_id)),
                None => self.warn_ignored_locale(&locale),
            }
        }
        languages
    }

    /// The warning for a locale that the project does not have.
    fn warn_ignored_locale(&self, locale: &PhpString) {
        self.logger.warning(
            &format!(
                "Ignored \"{}\" locale because it is not configured or mapped in the project.",
                text(locale.as_bytes())
            ),
            Vec::new(),
        );
    }
}

/// `$value` as an array; an empty one when it is not.
fn list(value: &Value) -> PhpArray {
    value.as_array().cloned().unwrap_or_default()
}

impl ProviderInterface for CrowdinProvider {
    fn class(&self) -> &str {
        CLASS
    }

    fn to_php_string(&self) -> PhpString {
        format!("crowdin://{}", self.endpoint).into()
    }

    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let mut file_ids = self.get_file_ids()?;
        let languages = self.get_languages()?;
        let language_ids = self.add_missing_languages(translator_bag, &languages)?;

        let default_locale_catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(|e| translation_error(&e))?;
        for domain in default_locale_catalogue.get_domains().values().map(string) {
            let domain = domain.as_bytes();
            let content = self.format_catalogue(&default_locale_catalogue, domain)?;

            if let Some(file_id) = file_id(&file_ids, domain) {
                let provider_catalogue = self.load_source_file(file_id, domain)?;
                let all_messages = array_replace(
                    provider_catalogue.all(Some(domain)),
                    &default_locale_catalogue.all(Some(domain)),
                );

                let content = self.format_catalogue(
                    &MessageCatalogue::new(
                        self.default_locale.as_str(),
                        domain_messages(domain, all_messages),
                    ),
                    domain,
                )?;

                self.update_file(file_id, domain, &content)?;
            } else {
                let file = self.add_file(domain, &content)?.unwrap_or_default();

                file_ids.insert(Key::from_bytes(domain), at(&file, "id").clone());
            }
        }

        let mut responses = Vec::new();

        for catalogue in translator_bag.get_catalogues() {
            let locale = catalogue.get_locale();

            if locale.as_bytes() == self.default_locale.as_bytes() {
                continue;
            }
            let Some(language_id) = set(&language_ids, locale.as_bytes()) else {
                self.warn_ignored_locale(&locale);

                continue;
            };
            if languages.source.identical(language_id) {
                continue;
            }

            for domain in catalogue.get_domains().values().map(string) {
                let domain = domain.as_bytes();
                if catalogue.all(Some(domain)).is_empty() {
                    continue;
                }

                if let Some(file_id) = file_id(&file_ids, domain) {
                    let content = self.format_catalogue(&catalogue, domain)?;
                    responses.push(self.import_translations(
                        file_id,
                        domain,
                        &content,
                        language_id,
                    )?);
                }
            }
        }

        self.wait_for_import_completion(responses)
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>> {
        let file_ids = self.get_file_ids()?;
        let Languages { ids, source, .. } = self.get_languages()?;

        let domains: Vec<PhpString> = if domains.is_empty() {
            file_ids.keys().map(key_string).collect()
        } else {
            domains.values().map(string).collect()
        };

        let languages = self.languages_to_read(&ids, locales);

        let translator_bag = TranslatorBag::new();
        let mut responses = Vec::new();

        for domain in domains {
            let Some(file_id) = file_id(&file_ids, domain.as_bytes()) else {
                continue;
            };

            for (locale, language_id) in &languages {
                let response = if source.identical(language_id) {
                    self.download_source_file(file_id)?
                } else {
                    self.export_project_translations(language_id, file_id)?
                };

                responses.push((response, locale.clone(), domain.clone()));
            }
        }

        let mut downloads = Vec::new();
        for (response, locale, domain) in responses {
            if response.get_status_code().map_err(|e| client_error(&e))? == 204 {
                let content = response.get_content(false).map_err(|e| client_error(&e))?;
                self.logger.error(
                    &format!(
                        "No content in exported file: \"{}\".",
                        text(content.as_bytes())
                    ),
                    Vec::new(),
                );

                continue;
            }

            let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
            if status_code != 200 {
                let content = response.get_content(false).map_err(|e| client_error(&e))?;
                self.logger.error(
                    &format!("Unable to export file: \"{}\".", text(content.as_bytes())),
                    Vec::new(),
                );

                if status_code == 429 || status_code >= 500 {
                    return Err(provider_exception(
                        "Unable to export file.".to_owned(),
                        &response,
                    ));
                }

                continue;
            }

            let url = string(at(&data(&response)?, "url"));
            let response = self.request("GET", url.as_bytes(), PhpArray::new())?;
            downloads.push((response, locale, domain));
        }

        for (response, locale, domain) in downloads {
            let status_code = response.get_status_code().map_err(|e| client_error(&e))?;
            if status_code != 200 {
                let content = response.get_content(false).map_err(|e| client_error(&e))?;
                self.logger.error(
                    &format!(
                        "Unable to download file content: \"{}\".",
                        text(content.as_bytes())
                    ),
                    Vec::new(),
                );

                if status_code == 429 || status_code >= 500 {
                    return Err(provider_exception(
                        "Unable to download file content.".to_owned(),
                        &response,
                    ));
                }

                continue;
            }

            let content = response.get_content(true).map_err(|e| client_error(&e))?;
            if !content.as_bytes().starts_with(b"<?xml") {
                return Err(Error::new(
                    Class::InvalidResource,
                    format!(
                        "Crowdin did not return XLIFF content for locale \"{}\" and domain \"{}\".",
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
        }

        Ok(Arc::new(translator_bag))
    }

    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let file_ids = self.get_file_ids()?;
        let default_catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(|e| translation_error(&e))?;

        for (domain, messages) in default_catalogue.all(None).iter() {
            let domain = key_string(domain);
            let domain = domain.as_bytes();
            let Some(file_id) = file_id(&file_ids, domain) else {
                continue;
            };

            let provider_catalogue = self.load_source_file(file_id, domain)?;
            let empty = PhpArray::new();
            let existing_messages = array_diff_key(
                &provider_catalogue.all(Some(domain)),
                messages.as_array().unwrap_or(&empty),
            );

            let content = self.format_catalogue(
                &MessageCatalogue::new(
                    self.default_locale.as_str(),
                    domain_messages(domain, existing_messages),
                ),
                domain,
            )?;

            match self.update_file(file_id, domain, &content) {
                Ok(Some(_)) => {}
                Ok(None) => {
                    self.logger.warning(
                        &format!(
                            "Unable to update file \"{file_id}\" and domain \"{}\".",
                            text(domain)
                        ),
                        Vec::new(),
                    );
                }
                Err(e) if e.class == PROVIDER_EXCEPTION => {
                    let response = match e.properties.get(&Key::from("response")) {
                        Some(Value::Object(response)) => Arc::clone(response),
                        _ => return Err(e),
                    };
                    let mut thrown = ProviderException::new(
                        format!(
                            "Unable to update file \"{file_id}\" and domain \"{}\": \"{}\".",
                            text(domain),
                            text(e.message.as_bytes())
                        ),
                        response,
                        0,
                    )
                    .to_thrown();
                    thrown.previous = Some(Box::new(e));
                    return Err(thrown);
                }
                Err(e) => return Err(e),
            }
        }

        Ok(())
    }
}
