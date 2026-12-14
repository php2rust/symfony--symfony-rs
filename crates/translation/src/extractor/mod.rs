//! Port of Symfony\Component\Translation\Extractor: messages extracted
//! from source files into a catalogue. `PhpAstExtractor` (feature
//! `php-ast`) parses PHP with mago-syntax in place of nikic/php-parser.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Extractor/ExtractorInterface.php Extractor/ChainExtractor.php

pub mod abstract_file_extractor;
#[cfg(feature = "php-ast")]
pub mod php_ast;
#[cfg(feature = "php-ast")]
pub mod php_ast_extractor;
#[cfg(feature = "php-ast")]
pub mod visitor;

use std::sync::Arc;

pub use abstract_file_extractor::AbstractFileExtractor;
#[cfg(feature = "php-ast")]
pub use php_ast_extractor::PhpAstExtractor;

use crate::exception::Error;
use crate::message_catalogue::MessageCatalogue;

/// `string|iterable $resource`: a file or directory, or a list of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resource {
    Path(Vec<u8>),
    Paths(Vec<Vec<u8>>),
}

/// `ExtractorInterface`.
pub trait ExtractorInterface: Send + Sync {
    /// `extract($resource, $catalogue)`.
    fn extract(&self, resource: &Resource, catalogue: &MessageCatalogue) -> Result<(), Error>;

    /// `setPrefix($prefix)`.
    fn set_prefix(&self, prefix: &str);
}

/// `ChainExtractor`.
#[derive(Default, Clone)]
pub struct ChainExtractor {
    extractors: Vec<(String, Arc<dyn ExtractorInterface>)>,
}

impl std::fmt::Debug for ChainExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let formats: Vec<&str> = self.extractors.iter().map(|(f, _)| f.as_str()).collect();
        f.debug_struct("ChainExtractor")
            .field("formats", &formats)
            .finish()
    }
}

impl ChainExtractor {
    /// `new ChainExtractor()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `addExtractor($format, $extractor)`.
    pub fn add_extractor(&mut self, format: &str, extractor: Arc<dyn ExtractorInterface>) {
        match self.extractors.iter_mut().find(|(f, _)| f == format) {
            Some(slot) => slot.1 = extractor,
            None => self.extractors.push((format.to_owned(), extractor)),
        }
    }
}

impl ExtractorInterface for ChainExtractor {
    fn extract(&self, resource: &Resource, catalogue: &MessageCatalogue) -> Result<(), Error> {
        for (_, extractor) in &self.extractors {
            extractor.extract(resource, catalogue)?;
        }
        Ok(())
    }

    fn set_prefix(&self, prefix: &str) {
        for (_, extractor) in &self.extractors {
            extractor.set_prefix(prefix);
        }
    }
}
