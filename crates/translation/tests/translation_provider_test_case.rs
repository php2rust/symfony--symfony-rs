//! TranslationProviderTestCase.php at symfony/translation v8.2.2: the
//! translation directory, the files the tests write there and the
//! provider collection; plus the PHPUnit pieces the push and pull tests
//! use (a provider mock, object equality of translator bags,
//! `assertXmlStringEqualsXmlString()`).
//!
//! Upstream: symfony/translation Tests/Command/TranslationProviderTestCase.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::dom::{Document, LoadOptions, NodeId, NodeType, load_xml};
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rs_rustfony_translation::provider::{FilteringProvider, ProviderInterface};
use php2rs_rustfony_translation::translator_bag::{TranslatorBag, TranslatorBagInterface};
use php2rs_rustfony_translation::{ArrayLoader, LoaderInterface, MessageCatalogue};
use symfony_console::env::putenv;

use crate::common::{DefaultLocale, messages};

/// Each test case gets its own directory (`tempnam()`).
static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

/// `setUp()` and `tearDown()`: the default locale `en`, a terminal of
/// `119 + strlen(PHP_EOL)` columns (the commands' tests' own `setUp()`)
/// and an empty `translations` directory, removed afterwards.
pub struct TestCase {
    pub translation_app_dir: PathBuf,
    _locale: DefaultLocale,
}

impl TestCase {
    pub fn set_up() -> Self {
        let locale = DefaultLocale::en();
        putenv("COLUMNS", Some("120"));
        let translation_app_dir = std::env::temp_dir().join(format!(
            "sf_translation_{}_{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&translation_app_dir);
        std::fs::create_dir_all(translation_app_dir.join("translations"))
            .expect("create the translations directory");
        Self {
            translation_app_dir,
            _locale: locale,
        }
    }

    /// `$this->translationAppDir.'/translations'`.
    pub fn translations(&self) -> String {
        self.translation_app_dir
            .join("translations")
            .to_string_lossy()
            .into_owned()
    }

    fn file_name(&self, target_language: &str, file_name_pattern: &str) -> PathBuf {
        self.translation_app_dir
            .join("translations")
            .join(file_name_pattern.replace("%locale%", target_language))
    }

    /// `createYamlFile($messages, $targetLanguage, $fileNamePattern)`.
    pub fn create_yaml_file(
        &self,
        messages: &[(&str, &str)],
        target_language: &str,
        file_name_pattern: &str,
    ) -> PathBuf {
        let mut yaml_content = String::new();
        for (key, value) in messages {
            let _ = writeln!(yaml_content, "{key}: {value}");
        }
        yaml_content.push('\n');

        let filename = self.file_name(target_language, file_name_pattern);
        std::fs::write(&filename, yaml_content).expect("write the YAML file");
        filename
    }

    /// `createFile($messages, $targetLanguage, $fileNamePattern,
    /// $xlfVersion)`.
    pub fn create_file_version(
        &self,
        messages: &[(&str, &str)],
        target_language: &str,
        file_name_pattern: &str,
        xlf_version: &str,
    ) -> PathBuf {
        let xliff_content = if xlf_version == "xlf12" {
            let mut trans_units = String::new();
            for (key, value) in messages {
                let _ = write!(
                    trans_units,
                    "<trans-unit id=\"{key}\">\n    <source>{key}</source>\n    <target>{value}</target>\n</trans-unit>"
                );
            }
            format!(
                "<?xml version=\"1.0\"?>\n<xliff version=\"1.2\" xmlns=\"urn:oasis:names:tc:xliff:document:1.2\">\n    <file source-language=\"en\" target-language=\"{target_language}\" datatype=\"plaintext\" original=\"file.ext\">\n        <body>\n            {trans_units}\n        </body>\n    </file>\n</xliff>"
            )
        } else {
            let mut units = String::new();
            for (key, value) in messages {
                let _ = write!(
                    units,
                    "<unit id=\"{key}\">\n  <segment>\n    <source>{key}</source>\n    <target>{value}</target>\n  </segment>\n</unit>"
                );
            }
            format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:2.0\" version=\"2.0\" srcLang=\"en\" trgLang=\"{target_language}\">\n  <file id=\"messages.{target_language}\">\n    {units}\n  </file>\n</xliff>"
            )
        };

        let filename = self.file_name(target_language, file_name_pattern);
        std::fs::write(&filename, xliff_content).expect("write the XLIFF file");
        filename
    }

    /// `createFile($messages, $targetLanguage, $fileNamePattern)`.
    pub fn create_file(
        &self,
        messages: &[(&str, &str)],
        target_language: &str,
        file_name_pattern: &str,
    ) -> PathBuf {
        self.create_file_version(messages, target_language, file_name_pattern, "xlf12")
    }
}

impl Drop for TestCase {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.translation_app_dir);
        putenv("COLUMNS", None);
    }
}

/// `getProviderCollection($provider, $providerNames, $locales,
/// $domains)`: each name a `FilteringProvider` of the provider.
pub fn provider_collection(
    provider: &Arc<MockProvider>,
    provider_names: &[&str],
    locales: &[&str],
    domains: &[&str],
) -> php2rs_rustfony_translation::provider::TranslationProviderCollection {
    let provider: Arc<dyn ProviderInterface> = provider.clone();
    php2rs_rustfony_translation::provider::TranslationProviderCollection::new(
        provider_names.iter().map(|&name| {
            let filtering: Arc<dyn ProviderInterface> = Arc::new(FilteringProvider::new(
                provider.clone(),
                &list(locales),
                list(domains),
            ));
            (Key::from(name), filtering)
        }),
    )
}

/// A PHP list of strings.
pub fn list(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().map(|&v| Value::string(v)))
}

/// `$arrayLoader->load($messages, $locale, $domain)`.
pub fn array_load(pairs: &[(&str, &str)], locale: &str, domain: &str) -> MessageCatalogue {
    ArrayLoader
        .load_value(
            &Value::Array(messages(pairs)),
            locale.as_bytes(),
            domain.as_bytes(),
        )
        .expect("ArrayLoader loads an array")
}

/// `$xliffLoader->load($filename, $locale, $domain)`.
pub fn xliff_load(filename: &std::path::Path, locale: &str, domain: &str) -> MessageCatalogue {
    php2rs_rustfony_translation::XliffFileLoader::default()
        .load(
            filename.to_string_lossy().as_bytes(),
            locale.as_bytes(),
            domain.as_bytes(),
        )
        .expect("XliffFileLoader loads the file")
}

/// A bag of catalogues.
pub fn bag(catalogues: Vec<MessageCatalogue>) -> TranslatorBag {
    let bag = TranslatorBag::new();
    for catalogue in catalogues {
        bag.add_catalogue(catalogue).expect("add the catalogue");
    }
    bag
}

/// A translator bag as PHPUnit's object equality sees it: by locale, each
/// catalogue's messages, metadata, catalogue metadata and resources.
pub fn bag_value(bag: &dyn TranslatorBagInterface) -> Value {
    Value::Array(
        bag.get_catalogues()
            .iter()
            .map(|catalogue| {
                let (messages, metadata, catalogue_metadata) = catalogue.raw();
                // `$this->resources[$resource->__toString()] = $resource`.
                let resources: PhpArray = catalogue
                    .get_resources()
                    .iter()
                    .map(|resource| {
                        let name = resource.to_string();
                        (Key::from_bytes(&name), Value::string(PhpString::new(name)))
                    })
                    .collect();
                let properties = PhpArray::list([
                    Value::Array(messages),
                    Value::Array(metadata),
                    Value::Array(catalogue_metadata),
                    Value::Array(resources),
                ]);
                (
                    Key::from_bytes(catalogue.get_locale().as_bytes()),
                    Value::Array(properties),
                )
            })
            .collect(),
    )
}

/// `->with($bag)`: the bag a call got equals the expected one.
pub fn assert_bag_equals(expected: &dyn TranslatorBagInterface, actual: &Value) {
    let expected = bag_value(expected);
    assert!(
        phpunit_equals(&expected, actual),
        "expected {expected:?}, got {actual:?}"
    );
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `$this->createMock(ProviderInterface::class)` (or of
/// `FilteringProvider`, with `getDomains()`): it records its calls and
/// answers `read()` with the first bag it was given (PHPUnit uses the
/// first matching stub), `__toString()` with `null://default`.
#[derive(Debug, Default)]
pub struct MockProvider {
    read_return: Mutex<Option<Arc<TranslatorBag>>>,
    /// `getDomains()`, for a mock of `FilteringProvider`.
    domains: Option<PhpArray>,
    pub reads: Mutex<Vec<(PhpArray, PhpArray)>>,
    pub writes: Mutex<Vec<Value>>,
    written_messages: Mutex<Vec<HashMap<String, PhpArray>>>,
    pub deletes: Mutex<Vec<Value>>,
    pub to_string_calls: AtomicUsize,
}

impl MockProvider {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// A mock of `FilteringProvider` whose `getDomains()` returns these.
    pub fn filtering(domains: &[&str]) -> Arc<Self> {
        Arc::new(Self {
            domains: Some(list(domains)),
            ..Self::default()
        })
    }

    /// `->method('read')->willReturn($bag)`.
    pub fn will_read(&self, bag: TranslatorBag) {
        let mut read_return = lock(&self.read_return);
        if read_return.is_none() {
            *read_return = Some(Arc::new(bag));
        }
    }

    pub fn reads(&self) -> Vec<(PhpArray, PhpArray)> {
        lock(&self.reads).clone()
    }

    pub fn writes(&self) -> Vec<Value> {
        lock(&self.writes).clone()
    }

    /// Of each `write()`, `$bag->getCatalogue($locale)->all()` by locale.
    pub fn written_messages(&self) -> Vec<HashMap<String, PhpArray>> {
        lock(&self.written_messages).clone()
    }

    pub fn deletes(&self) -> Vec<Value> {
        lock(&self.deletes).clone()
    }

    pub fn to_string_calls(&self) -> usize {
        self.to_string_calls.load(Ordering::Relaxed)
    }
}

impl ProviderInterface for MockProvider {
    fn class(&self) -> &str {
        if self.domains.is_some() {
            "Mock_FilteringProvider"
        } else {
            "Mock_ProviderInterface"
        }
    }

    fn to_php_string(&self) -> PhpString {
        self.to_string_calls.fetch_add(1, Ordering::Relaxed);
        PhpString::from("null://default")
    }

    fn write(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        lock(&self.writes).push(bag_value(translator_bag));
        lock(&self.written_messages).push(
            translator_bag
                .get_catalogues()
                .iter()
                .map(|catalogue| {
                    let locale = catalogue.get_locale().to_string_lossy().into_owned();
                    (locale, catalogue.all(None))
                })
                .collect(),
        );
        Ok(())
    }

    fn read(&self, domains: &PhpArray, locales: &PhpArray) -> Result<Arc<TranslatorBag>, Thrown> {
        lock(&self.reads).push((domains.clone(), locales.clone()));
        Ok(lock(&self.read_return)
            .clone()
            .unwrap_or_else(|| Arc::new(TranslatorBag::new())))
    }

    fn delete(&self, translator_bag: &dyn TranslatorBagInterface) -> Result<(), Thrown> {
        lock(&self.deletes).push(bag_value(translator_bag));
        Ok(())
    }

    fn filtering_domains(&self) -> Option<PhpArray> {
        self.domains.clone()
    }
}

/// `assertXmlStringEqualsXmlString($expected, $actual)`: both documents
/// loaded without white-space-only text nodes and compared as canonical
/// XML (namespaces, names, attributes in canonical order, text).
pub fn assert_xml_string_equals_xml_string(expected: &str, actual: &[u8]) {
    let expected = canonical(expected.as_bytes());
    let actual = canonical(actual);
    assert_eq!(expected, actual);
}

fn canonical(xml: &[u8]) -> String {
    let loaded = load_xml(xml, LoadOptions::default()).expect("the XML loads");
    let document = loaded.document.expect("the XML is well-formed");
    let mut out = String::new();
    if let Some(root) = document.document_element() {
        write_node(&document, root, &mut out);
    }
    out
}

fn write_node(document: &Document, node: NodeId, out: &mut String) {
    match document.node_type(node) {
        NodeType::Element => {
            let _ = write!(
                out,
                "<{{{}}}{}",
                document.namespace_uri(node).unwrap_or_default(),
                document.local_name(node).unwrap_or_default()
            );
            let mut attributes: Vec<_> = document
                .attributes(node)
                .iter()
                .map(|a| {
                    (
                        a.namespace_uri.clone().unwrap_or_default(),
                        a.local_name.clone(),
                        a.value.clone(),
                    )
                })
                .collect();
            attributes.sort();
            for (namespace, name, value) in attributes {
                let _ = write!(out, " {{{namespace}}}{name}={value:?}");
            }
            out.push('>');
            for &child in document.children(node) {
                write_node(document, child, out);
            }
            out.push_str("</>");
        }
        NodeType::Text | NodeType::CData => {
            let text = document.node_value(node).unwrap_or_default();
            if !text.trim().is_empty() {
                out.push_str(text);
            }
        }
        _ => {}
    }
}
