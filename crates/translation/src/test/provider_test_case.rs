//! Port of Symfony\Component\Translation\Test\ProviderTestCase.php: what a
//! provider's test shares. The HTTP client (`getClient()`, a
//! `MockHttpClient`) is the bridge test's own: this crate does not depend
//! on symfony-http-client.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Test/ProviderTestCase.php

use std::sync::Arc;

use psr_log::{LoggerInterface, NullLogger};

use crate::dumper::XliffFileDumper;
use crate::loader::{ArrayLoader, LoaderInterface};
use crate::provider::ProviderInterface;
use crate::translator_bag::TranslatorBag;

/// `abstract class ProviderTestCase`: its properties, each made on first
/// use by its getter (`??=`).
#[derive(Default)]
pub struct ProviderTestCase {
    /// `$this->logger`.
    pub logger: Option<Arc<dyn LoggerInterface>>,
    /// `$this->defaultLocale`.
    pub default_locale: Option<String>,
    /// `$this->loader`.
    pub loader: Option<Arc<dyn LoaderInterface>>,
    /// `$this->xliffFileDumper`.
    pub xliff_file_dumper: Option<XliffFileDumper>,
    /// `$this->translatorBag`.
    pub translator_bag: Option<Arc<TranslatorBag>>,
}

impl ProviderTestCase {
    /// `testToString($provider, $expected)`: `(string) $provider`.
    pub fn to_string(provider: &dyn ProviderInterface) -> String {
        String::from_utf8_lossy(provider.to_php_string().as_bytes()).into_owned()
    }

    /// `getLoader()`.
    pub fn get_loader(&mut self) -> Arc<dyn LoaderInterface> {
        Arc::clone(self.loader.get_or_insert_with(|| Arc::new(ArrayLoader)))
    }

    /// `getLogger()`.
    pub fn get_logger(&mut self) -> Arc<dyn LoggerInterface> {
        Arc::clone(self.logger.get_or_insert_with(|| Arc::new(NullLogger)))
    }

    /// `getDefaultLocale()`.
    pub fn get_default_locale(&mut self) -> String {
        self.default_locale
            .get_or_insert_with(|| "en".to_owned())
            .clone()
    }

    /// `getXliffFileDumper()`.
    pub fn get_xliff_file_dumper(&mut self) -> XliffFileDumper {
        self.xliff_file_dumper
            .get_or_insert_with(|| XliffFileDumper::new("xlf"))
            .clone()
    }

    /// `getTranslatorBag()`.
    pub fn get_translator_bag(&mut self) -> Arc<TranslatorBag> {
        Arc::clone(
            self.translator_bag
                .get_or_insert_with(|| Arc::new(TranslatorBag::new())),
        )
    }
}
