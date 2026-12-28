//! Port of Symfony\Component\AssetMapper\ImportMap\ImportMapEntries.php:
//! the entries of `importmap.php`, by import name, in order.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/ImportMapEntries.php

use php2rs_compatibility_tools::value::Key;

use super::ImportMapEntry;
use crate::exception::{Class, Error, Result};

/// `class ImportMapEntries implements \IteratorAggregate`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportMapEntries {
    /// Keyed as a PHP array is: numeric import names are integer keys.
    entries: Vec<(Key, ImportMapEntry)>,
}

impl ImportMapEntries {
    /// `new ImportMapEntries($entries)`.
    pub fn new(entries: impl IntoIterator<Item = ImportMapEntry>) -> Self {
        let mut this = Self::default();
        for entry in entries {
            this.add(entry);
        }
        this
    }

    /// `add($entry)`: a new name goes last, an existing one keeps its
    /// place.
    pub fn add(&mut self, entry: ImportMapEntry) {
        let key = Key::from_bytes(&entry.import_name);
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = entry,
            None => self.entries.push((key, entry)),
        }
    }

    /// `has($importName)`.
    pub fn has(&self, import_name: &[u8]) -> bool {
        let key = Key::from_bytes(import_name);
        self.entries.iter().any(|(k, _)| *k == key)
    }

    /// `get($importName)`.
    pub fn get(&self, import_name: &[u8]) -> Result<&ImportMapEntry> {
        let key = Key::from_bytes(import_name);
        self.entries
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, e)| e)
            .ok_or_else(|| {
                Error::new(
                    Class::InvalidArgument,
                    [
                        b"The importmap entry \"".as_slice(),
                        import_name,
                        b"\" does not exist.",
                    ]
                    .concat(),
                )
            })
    }

    /// `getIterator()`.
    pub fn iter(&self) -> impl Iterator<Item = &ImportMapEntry> {
        self.entries.iter().map(|(_, e)| e)
    }

    /// `remove($packageName)`.
    pub fn remove(&mut self, package_name: &[u8]) {
        let key = Key::from_bytes(package_name);
        self.entries.retain(|(k, _)| *k != key);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl<'a> IntoIterator for &'a ImportMapEntries {
    type Item = &'a ImportMapEntry;
    type IntoIter = std::iter::Map<
        std::slice::Iter<'a, (Key, ImportMapEntry)>,
        fn(&'a (Key, ImportMapEntry)) -> &'a ImportMapEntry,
    >;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.iter().map(|(_, e)| e)
    }
}
