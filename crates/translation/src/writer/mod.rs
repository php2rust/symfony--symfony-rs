//! Port of Symfony\Component\Translation\Writer: a catalogue written by
//! the dumper of a format.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Writer/TranslationWriterInterface.php Writer/TranslationWriter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};

use crate::dumper::DumperInterface;
use crate::exception::{Class, Error};
use crate::message_catalogue::MessageCatalogue;

/// `TranslationWriterInterface`.
pub trait TranslationWriterInterface: Send + Sync {
    /// `write($catalogue, $format, $options)`.
    fn write(
        &self,
        catalogue: &MessageCatalogue,
        format: &str,
        options: &PhpArray,
    ) -> Result<(), Error>;

    /// `getFormats()`, which `TranslationWriter` has but the interface
    /// does not: the formats a writer has a dumper for.
    fn get_formats(&self) -> Vec<String>;
}

/// `TranslationWriter`.
#[derive(Default, Clone)]
pub struct TranslationWriter {
    dumpers: Vec<(String, Arc<dyn DumperInterface>)>,
}

impl std::fmt::Debug for TranslationWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TranslationWriter")
            .field("formats", &self.get_formats())
            .finish()
    }
}

impl TranslationWriter {
    /// `new TranslationWriter()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `addDumper($format, $dumper)`.
    pub fn add_dumper(&mut self, format: &str, dumper: Arc<dyn DumperInterface>) {
        match self.dumpers.iter_mut().find(|(f, _)| f == format) {
            Some(slot) => slot.1 = dumper,
            None => self.dumpers.push((format.to_owned(), dumper)),
        }
    }
}

impl TranslationWriterInterface for TranslationWriter {
    fn write(
        &self,
        catalogue: &MessageCatalogue,
        format: &str,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let Some((_, dumper)) = self.dumpers.iter().find(|(f, _)| f == format) else {
            return Err(Error::new(
                Class::InvalidArgument,
                format!("There is no dumper associated with format \"{format}\"."),
            ));
        };

        // get the right dumper
        if let Some(path) = options
            .get(&Key::from("path"))
            .filter(|v| !matches!(v, php2rs_compatibility_tools::value::Value::Null))
        {
            let path = path.to_php_string().unwrap_or_default();
            let dir = php2rs_compatibility_tools::value::path::to_path(path.as_bytes())
                .unwrap_or_default();
            if !dir.is_dir() && std::fs::create_dir_all(&dir).is_err() && !dir.is_dir() {
                return Err(Error::new(
                    Class::Runtime,
                    format!(
                        "Translation Writer was not able to create directory \"{}\".",
                        path.to_string_lossy()
                    ),
                ));
            }
        }

        // save
        dumper.dump(catalogue, options)
    }

    fn get_formats(&self) -> Vec<String> {
        self.dumpers.iter().map(|(f, _)| f.clone()).collect()
    }
}
