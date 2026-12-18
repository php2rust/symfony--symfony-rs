//! Port of Symfony\Component\Translation\Bridge\Crowdin\CrowdinProvider.php.
//!
//! In Crowdin, file names are Symfony's translation domains, identifiers
//! are the translation keys and translations are the translated messages.
//!
//! The wait for the imports polls each second, as PHP's `sleep(1)`, for
//! at most 300 seconds.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/crowdin-translation-provider CrowdinProvider.php

use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

use php_value::{Key, PhpArray, PhpString, Thrown, Value};
use psr_log::LoggerInterface;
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
}

impl fmt::Debug for CrowdinProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CrowdinProvider")
            .field("default_locale", &self.default_locale)
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

type Result<T> = std::result::Result<T, Thrown>;

/// The file ids by file name (`getFileList()`).
type FileList = Vec<(PhpString, Value)>;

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

/// `str_replace('_', '-', $locale)`.
fn dashed(locale: &[u8]) -> Value {
    Value::string(
        locale
            .iter()
            .map(|b| if *b == b'_' { b'-' } else { *b })
            .collect::<Vec<u8>>(),
    )
}

/// `$domain.'.xlf'`.
fn file_name(domain: &[u8]) -> Vec<u8> {
    let mut name = domain.to_vec();
    name.extend_from_slice(b".xlf");
    name
}

/// `getFileIdByDomain($filesMap, $domain)`: the id when it is truthy.
fn get_file_id_by_domain(files_map: &FileList, domain: &[u8]) -> Option<i64> {
    let name = file_name(domain);
    files_map
        .iter()
        .rev()
        .find(|(n, _)| n.as_bytes() == name.as_slice())
        .map(|(_, id)| id)
        .filter(|id| id.is_truthy())
        .map(int)
}

/// `array_merge($a, $b)`: string keys overwritten, integer keys renumbered.
fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for array in [a, b] {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    let _ = merged.push(value.clone());
                }
                Key::Str(_) => {
                    merged.insert(key.clone(), value.clone());
                }
            }
        }
    }
    merged
}

/// `array_diff($a, $b)`: the entries of `$a` whose string is not one of
/// `$b`'s, keys kept.
fn array_diff(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let strings: Vec<PhpString> = b.values().map(string).collect();
    a.iter()
        .filter(|(_, value)| !strings.contains(&string(value)))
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
    /// $defaultLocale, $endpoint)`.
    pub fn new(
        client: Arc<dyn HttpClientInterface>,
        loader: Arc<dyn LoaderInterface>,
        logger: Arc<dyn LoggerInterface>,
        xliff_file_dumper: XliffFileDumper,
        default_locale: &str,
        endpoint: &str,
    ) -> Self {
        Self {
            client,
            loader,
            logger,
            xliff_file_dumper,
            default_locale: default_locale.to_owned(),
            endpoint: endpoint.to_owned(),
        }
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

                    if status_code >= 500 {
                        return Err(provider_exception(
                            "Unable to upload translations to Crowdin.".to_owned(),
                            &response,
                        ));
                    }

                    continue;
                }

                let identifier = string(at(&data(&response)?, "identifier"));
                let import_status_response =
                    self.check_import_translations_status(identifier.as_bytes())?;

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
            b"files",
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

            if status_code >= 500 {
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
            format!("files/{file_id}").as_bytes(),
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

            if status_code >= 500 {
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

    /// `importTranslations($fileId, $domain, $content, $locale)`.
    fn import_translations(
        &self,
        file_id: i64,
        domain: &[u8],
        content: &[u8],
        locale: &[u8],
    ) -> Result<Response> {
        let storage_id = self.add_storage(domain, content)?;
        self.request(
            "POST",
            b"translations/imports",
            json(vec![
                ("storageId", Value::Int(storage_id)),
                (
                    "languageIds",
                    Value::Array(PhpArray::list([dashed(locale)])),
                ),
                ("fileId", Value::Int(file_id)),
            ]),
        )
    }

    /// `checkImportTranslationsStatus($importTranslationId)`.
    fn check_import_translations_status(&self, import_translation_id: &[u8]) -> Result<Response> {
        let mut url = b"translations/imports/".to_vec();
        url.extend_from_slice(import_translation_id);
        self.request("GET", &url, PhpArray::new())
    }

    /// `exportProjectTranslations($languageId, $fileId)`.
    fn export_project_translations(&self, language_id: &[u8], file_id: i64) -> Result<Response> {
        self.request(
            "POST",
            b"translations/exports",
            json(vec![
                ("targetLanguageId", dashed(language_id)),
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
            format!("files/{file_id}/download").as_bytes(),
            PhpArray::new(),
        )
    }

    /// `addStorage($domain, $content)`: the storage id.
    fn add_storage(&self, domain: &[u8], content: &[u8]) -> Result<i64> {
        let mut headers = PhpArray::new();
        headers.insert(
            "Crowdin-API-FileName",
            Value::string(php_value::url::urlencode(&file_name(domain))),
        );
        headers.insert("Content-Type", Value::from("application/octet-stream"));
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("body", Value::string(content));
        let response = self.request("POST", b"../../storages", options)?;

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

    /// `getFileList()`: file ids by file name.
    fn get_file_list(&self) -> Result<FileList> {
        let response = self.request("GET", b"files", PhpArray::new())?;

        if response.get_status_code().map_err(|e| client_error(&e))? != 200 {
            return Err(provider_exception(
                "Unable to list Crowdin files.".to_owned(),
                &response,
            ));
        }

        let file_list = data(&response)?;
        Ok(file_list.as_array().map_or_else(Vec::new, |files| {
            files
                .values()
                .map(|file| {
                    let file = at(file, "data");
                    (string(at(file, "name")), at(file, "id").clone())
                })
                .collect()
        }))
    }

    /// `getLanguageMapping()`: Crowdin's language ids by locale.
    fn get_language_mapping(&self) -> Result<Vec<(PhpString, PhpString)>> {
        let response = self.request("GET", b"", PhpArray::new())?;

        if response.get_status_code().map_err(|e| client_error(&e))? != 200 {
            return Err(provider_exception(
                "Unable to get project info.".to_owned(),
                &response,
            ));
        }

        let project_info = data(&response)?;
        let mut mapping = Vec::new();
        if let Some(language_mapping) = at(&project_info, "languageMapping").as_array() {
            for (key, value) in language_mapping.iter() {
                let key = match key {
                    Key::Int(i) => PhpString::from(i.to_string()),
                    Key::Str(s) => s.clone(),
                };
                mapping.push((string(at(value, "locale")), key));
            }
        }

        Ok(mapping)
    }
}

/// `$languageMapping[$locale] ?? $locale`.
fn language_id(mapping: &[(PhpString, PhpString)], locale: &PhpString) -> PhpString {
    mapping
        .iter()
        .rev()
        .find(|(l, _)| l == locale)
        .map_or_else(|| locale.clone(), |(_, id)| id.clone())
}

impl ProviderInterface for CrowdinProvider {
    fn class(&self) -> &str {
        CLASS
    }

    fn to_php_string(&self) -> PhpString {
        format!("crowdin://{}", self.endpoint).into()
    }

    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<()> {
        let mut file_list = self.get_file_list()?;
        let language_mapping = self.get_language_mapping()?;

        let default_locale_catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(|e| translation_error(&e))?;
        for domain in default_locale_catalogue.get_domains().values().map(string) {
            let domain = domain.as_bytes();
            let content = self.format_catalogue(&default_locale_catalogue, domain)?;

            if let Some(file_id) = get_file_id_by_domain(&file_list, domain) {
                let provider_catalogue = self.load_source_file(file_id, domain)?;
                let all_messages = array_merge(
                    &provider_catalogue.all(Some(domain)),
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

                file_list.push((string(at(&file, "name")), at(&file, "id").clone()));
            }
        }

        let mut responses = Vec::new();

        for catalogue in translator_bag.get_catalogues() {
            let locale = catalogue.get_locale();

            if locale.as_bytes() == self.default_locale.as_bytes() {
                continue;
            }

            for domain in catalogue.get_domains().values().map(string) {
                let domain = domain.as_bytes();
                if catalogue.all(Some(domain)).is_empty() {
                    continue;
                }

                if let Some(file_id) = get_file_id_by_domain(&file_list, domain) {
                    let content = self.format_catalogue(&catalogue, domain)?;
                    responses.push(self.import_translations(
                        file_id,
                        domain,
                        &content,
                        language_id(&language_mapping, &locale).as_bytes(),
                    )?);
                }
            }
        }

        self.wait_for_import_completion(responses)
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>> {
        let file_list = self.get_file_list()?;
        let language_mapping = self.get_language_mapping()?;

        let translator_bag = TranslatorBag::new();
        let mut responses = Vec::new();

        for domain in domains.values().map(string) {
            let Some(file_id) = get_file_id_by_domain(&file_list, domain.as_bytes()) else {
                continue;
            };

            for locale in locales.values().map(string) {
                let response = if locale.as_bytes() == self.default_locale.as_bytes() {
                    self.download_source_file(file_id)?
                } else {
                    self.export_project_translations(
                        language_id(&language_mapping, &locale).as_bytes(),
                        file_id,
                    )?
                };

                responses.push((response, locale, domain.clone()));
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

                if status_code >= 500 {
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

                if status_code >= 500 {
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
        let file_list = self.get_file_list()?;
        let default_catalogue = translator_bag
            .get_catalogue(Some(&self.default_locale))
            .map_err(|e| translation_error(&e))?;

        for (domain, messages) in default_catalogue.all(None).iter() {
            let domain = match domain {
                Key::Int(i) => PhpString::from(i.to_string()),
                Key::Str(s) => s.clone(),
            };
            let domain = domain.as_bytes();
            let Some(file_id) = get_file_id_by_domain(&file_list, domain) else {
                continue;
            };

            let provider_catalogue = self.load_source_file(file_id, domain)?;
            let empty = PhpArray::new();
            let existing_messages = array_diff(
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
