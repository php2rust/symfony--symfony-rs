//! Port of Symfony\Component\Translation\Reader: the translation files of
//! a directory (`<domain>.<locale>.<format>`, found recursively as
//! Finder finds them) loaded into a catalogue by their format's loader.
//!
//! Finder's order (directory iteration order) is the file system's; this
//! port sorts the files of each format by path.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Reader/TranslationReaderInterface.php Reader/TranslationReader.php

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::exception::Error;
use crate::loader::LoaderInterface;
use crate::message_catalogue::MessageCatalogue;

/// `TranslationReaderInterface`.
pub trait TranslationReaderInterface: Send + Sync {
    /// `read($directory, $catalogue)`.
    fn read(&self, directory: &[u8], catalogue: &MessageCatalogue) -> Result<(), Error>;
}

/// `TranslationReader`.
#[derive(Default, Clone)]
pub struct TranslationReader {
    loaders: Vec<(String, Arc<dyn LoaderInterface>)>,
}

impl std::fmt::Debug for TranslationReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let formats: Vec<&str> = self.loaders.iter().map(|(f, _)| f.as_str()).collect();
        f.debug_struct("TranslationReader")
            .field("formats", &formats)
            .finish()
    }
}

/// The files under `dir`, recursively (Finder's `files()->in($dir)`).
fn files_in(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_in(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

impl TranslationReader {
    /// `new TranslationReader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `addLoader($format, $loader)`.
    pub fn add_loader(&mut self, format: &str, loader: Arc<dyn LoaderInterface>) {
        match self.loaders.iter_mut().find(|(f, _)| f == format) {
            Some(slot) => slot.1 = loader,
            None => self.loaders.push((format.to_owned(), loader)),
        }
    }
}

impl TranslationReaderInterface for TranslationReader {
    fn read(&self, directory: &[u8], catalogue: &MessageCatalogue) -> Result<(), Error> {
        let Some(dir) =
            php2rs_compatibility_tools::value::path::to_path(directory).filter(|d| d.is_dir())
        else {
            return Ok(());
        };
        let mut files = Vec::new();
        files_in(&dir, &mut files);
        files.sort();

        let locale = catalogue.get_locale();
        for (format, loader) in &self.loaders {
            // load any existing translation files
            let mut extension = locale.as_bytes().to_vec();
            extension.push(b'.');
            extension.extend_from_slice(format.as_bytes());
            for file in &files {
                let name = php2rs_compatibility_tools::value::path::from_path(Path::new(
                    file.file_name().unwrap_or_default(),
                ));
                // ->name('*.'.$extension)
                if name.len() <= extension.len()
                    || !name.ends_with(&extension)
                    || name[name.len() - extension.len() - 1] != b'.'
                {
                    continue;
                }
                let domain = &name[..name.len() - extension.len() - 1];
                let pathname = php2rs_compatibility_tools::value::path::from_path(file);
                catalogue.add_catalogue(&loader.load(&pathname, locale.as_bytes(), domain)?)?;
            }
        }
        Ok(())
    }
}
