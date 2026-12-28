//! Port of Symfony\Bridge\Twig\Translation\TwigExtractor.php: extracts the
//! messages of Twig templates with the `TranslationExtension`'s
//! `TranslationNodeVisitor`.
//!
//! The environment is the `twig` service ([`EnvironmentObject`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Translation/TwigExtractor.php

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use symfony_translation::exception::{Class, Error};
use symfony_translation::extractor::abstract_file_extractor::AbstractFileExtractor;
use symfony_translation::extractor::{ExtractorInterface, Resource};
use symfony_translation::message_catalogue::MessageCatalogue;
use twig::Source;

use crate::extension::TranslationExtension;
use crate::service::EnvironmentObject;

/// `class TwigExtractor extends AbstractFileExtractor implements
/// ExtractorInterface`.
#[derive(Debug)]
pub struct TwigExtractor {
    twig: Arc<EnvironmentObject>,
    /// Default domain for found messages.
    default_domain: String,
    /// Prefix for found message.
    prefix: Mutex<Vec<u8>>,
}

/// PHP's `trim()`: the bytes " \t\n\r\0\x0B" at both ends.
fn trim(bytes: &[u8]) -> &[u8] {
    let is_space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b);
    let start = bytes
        .iter()
        .position(|b| !is_space(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !is_space(b))
        .map_or(start, |end| end + 1);
    &bytes[start..end]
}

impl TwigExtractor {
    /// `new TwigExtractor($twig)`.
    #[must_use]
    pub fn new(twig: Arc<EnvironmentObject>) -> Self {
        Self {
            twig,
            default_domain: "messages".to_owned(),
            prefix: Mutex::new(Vec::new()),
        }
    }

    /// `extractTemplate($template, $catalogue)`.
    ///
    /// # Errors
    ///
    /// The Twig error of a template that does not parse, or of an
    /// environment without the `TranslationExtension`.
    pub fn extract_template(
        &self,
        template: &[u8],
        catalogue: &MessageCatalogue,
    ) -> Result<(), twig::Error> {
        let prefix = self
            .prefix
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        self.twig.with_environment(|environment| {
            let extension = environment.extension(TranslationExtension::CLASS)?;
            let visitor = extension
                .as_any()
                .and_then(|any| any.downcast_ref::<TranslationExtension>())
                .ok_or_else(|| {
                    twig::Error::logic(format!(
                        "The \"{}\" extension is not enabled.",
                        TranslationExtension::CLASS
                    ))
                })?
                .get_translation_node_visitor();
            visitor.enable();

            environment.parse(environment.tokenize(Source::new(template.to_vec(), ""))?)?;

            for (message, domain) in visitor.get_messages() {
                let message = trim(message.as_deref().unwrap_or_default());
                let domain = match domain {
                    // `$message[1] ?: $this->defaultDomain`
                    Some(domain) if !domain.is_empty() && domain != b"0" => domain,
                    _ => self.default_domain.as_bytes().to_vec(),
                };
                catalogue.set(message, &[prefix.as_slice(), message].concat(), &domain);
            }

            visitor.disable();
            Ok(())
        })
    }
}

impl ExtractorInterface for TwigExtractor {
    /// `extract($resource, $catalogue)`: the errors of the templates are
    /// ignored (these should be fixed by using the linter).
    fn extract(&self, resource: &Resource, catalogue: &MessageCatalogue) -> Result<(), Error> {
        for file in self.extract_files(resource)? {
            let content = std::fs::read(&file).map_err(|e| {
                Error::new(
                    Class::Runtime,
                    format!("file_get_contents({}): {e}", file.display()),
                )
            })?;
            // ignore errors, these should be fixed by using the linter
            let _ = self.extract_template(&content, catalogue);
        }
        Ok(())
    }

    fn set_prefix(&self, prefix: &str) {
        *self.prefix.lock().unwrap_or_else(PoisonError::into_inner) = prefix.as_bytes().to_vec();
    }
}

impl AbstractFileExtractor for TwigExtractor {
    /// `canBeExtracted($file)`.
    fn can_be_extracted(&self, file: &[u8]) -> Result<bool, Error> {
        Ok(self.is_file(file)?
            && php2rs_compatibility_tools::value::path::to_path(file)
                .is_some_and(|path| path.extension().is_some_and(|e| e == "twig")))
    }

    /// `extractFromDirectory($directory)`.
    fn extract_from_directory(&self, resource: &Resource) -> Result<Vec<PathBuf>, Error> {
        let Resource::Path(directory) = resource else {
            return Ok(Vec::new());
        };
        let mut finder = symfony_finder::Finder::new();
        finder.files().name("*.twig");
        finder
            .r#in(directory.as_slice())
            .map_err(|e| Error::new(Class::InvalidArgument, e.to_string()))?;
        let mut files = Vec::new();
        for file in finder
            .get_iterator()
            .map_err(|e| Error::new(Class::InvalidArgument, e.to_string()))?
        {
            let file = file.map_err(|e| Error::new(Class::Runtime, e.to_string()))?;
            files.push(
                php2rs_compatibility_tools::value::path::to_path(file.get_pathname())
                    .unwrap_or_default(),
            );
        }
        Ok(files)
    }
}
