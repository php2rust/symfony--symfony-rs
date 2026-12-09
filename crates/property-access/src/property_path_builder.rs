//! Port of Symfony\Component\PropertyAccess\PropertyPathBuilder.php
//!
//! Upstream keeps the elements and their index flags in two PHP arrays
//! keyed by offset. [`replace`](PropertyPathBuilder::replace) sorts only
//! the elements by key, and `array_slice()` renumbers in iteration order,
//! so the two arrays are kept here as ordered maps ([`OffsetMap`]) that
//! behave as PHP arrays do.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access PropertyPathBuilder.php

use std::fmt;

use crate::exception::{Class, Error};
use crate::property_path::{PropertyPath, PropertyPathInterface};

/// A PHP array with int keys: entries keep the order in which their keys
/// were first set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct OffsetMap<T> {
    entries: Vec<(i64, T)>,
}

impl<T: Clone> OffsetMap<T> {
    fn get(&self, key: i64) -> Option<&T> {
        self.entries.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    /// `$array[$key] = $value`.
    fn set(&mut self, key: i64, value: T) {
        match self.entries.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = value,
            None => self.entries.push((key, value)),
        }
    }

    /// `$array[] = $value`.
    fn push(&mut self, value: T) {
        let key = self
            .entries
            .iter()
            .map(|(k, _)| k + 1)
            .max()
            .unwrap_or(0)
            .max(0);
        self.entries.push((key, value));
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    /// `ksort($array)`.
    fn ksort(&mut self) {
        self.entries.sort_by_key(|(k, _)| *k);
    }

    /// `$array = array_slice($array, 0, $length)`: the first entries,
    /// renumbered from 0.
    fn slice(&mut self, length: i64) {
        let length = usize::try_from(length).unwrap_or(0);
        self.entries.truncate(length);
        for (i, entry) in self.entries.iter_mut().enumerate() {
            entry.0 = i64::try_from(i).unwrap_or(i64::MAX);
        }
    }

    fn iter(&self) -> impl Iterator<Item = &(i64, T)> {
        self.entries.iter()
    }
}

fn length_of(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// A path given as a string or as a path object.
#[derive(Debug, Clone, Copy)]
pub enum PathArg<'a> {
    String(&'a str),
    Path(&'a dyn PropertyPathInterface),
}

impl<'a> From<&'a str> for PathArg<'a> {
    fn from(path: &'a str) -> Self {
        Self::String(path)
    }
}

impl<'a> From<&'a PropertyPath> for PathArg<'a> {
    fn from(path: &'a PropertyPath) -> Self {
        Self::Path(path)
    }
}

/// Builds and changes property paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PropertyPathBuilder {
    elements: OffsetMap<Option<String>>,
    is_index: OffsetMap<Option<bool>>,
}

/// What `$path->getElement($i)` and `$path->isIndex($i)` give, read from a
/// string or path object.
fn element_and_kind(path: &dyn PropertyPathInterface, index: i64) -> Result<(String, bool), Error> {
    Ok((path.get_element(index)?, path.is_index(index)?))
}

impl PropertyPathBuilder {
    /// `new PropertyPathBuilder($path)`.
    pub fn new(path: Option<PathArg<'_>>) -> Result<Self, Error> {
        let mut builder = Self::default();
        if let Some(path) = path {
            builder.append(path, 0, 0)?;
        }
        Ok(builder)
    }

    /// `append($path, $offset, $length)`: appends a (sub-) path. `length`
    /// 0 appends to the end of `path`.
    pub fn append(&mut self, path: PathArg<'_>, offset: i64, length: i64) -> Result<(), Error> {
        let parsed;
        let path: &dyn PropertyPathInterface = match path {
            PathArg::String(string) => {
                parsed = PropertyPath::new(string)?;
                &parsed
            }
            PathArg::Path(path) => path,
        };
        let end = if length == 0 {
            length_of(path.get_length())
        } else {
            offset + length
        };
        for offset in offset..end {
            let (element, is_index) = element_and_kind(path, offset)?;
            self.elements.push(Some(element));
            self.is_index.push(Some(is_index));
        }
        Ok(())
    }

    /// `appendIndex($name)`.
    pub fn append_index(&mut self, name: &str) {
        self.elements.push(Some(name.to_owned()));
        self.is_index.push(Some(true));
    }

    /// `appendProperty($name)`.
    pub fn append_property(&mut self, name: &str) {
        self.elements.push(Some(name.to_owned()));
        self.is_index.push(Some(false));
    }

    fn has_element(&self, offset: i64) -> bool {
        matches!(self.elements.get(offset), Some(Some(_)))
    }

    /// `remove($offset, $length)`: removes elements from the path.
    pub fn remove(&mut self, offset: i64, length: i64) -> Result<(), Error> {
        if !self.has_element(offset) {
            return Err(Error::new(
                Class::OutOfBounds,
                format!("The offset \"{offset}\" is not within the property path."),
            ));
        }
        self.resize(offset, length, 0);
        Ok(())
    }

    /// `replace($offset, $length, $path, $pathOffset, $pathLength)`:
    /// replaces `length` elements from `offset` (negative counts from the
    /// end) with a sub-path of `path`. `path_length` 0 takes the rest of
    /// `path`.
    pub fn replace(
        &mut self,
        offset: i64,
        length: i64,
        path: PathArg<'_>,
        path_offset: i64,
        path_length: i64,
    ) -> Result<(), Error> {
        let parsed;
        let path: &dyn PropertyPathInterface = match path {
            PathArg::String(string) => {
                parsed = PropertyPath::new(string)?;
                &parsed
            }
            PathArg::Path(path) => path,
        };

        let own_length = length_of(self.get_length());
        let offset = if offset < 0 && offset.abs() <= own_length {
            own_length + offset
        } else if !self.has_element(offset) {
            return Err(Error::new(
                Class::OutOfBounds,
                format!("The offset {offset} is not within the property path"),
            ));
        } else {
            offset
        };

        let path_length = if path_length == 0 {
            length_of(path.get_length()) - path_offset
        } else {
            path_length
        };

        self.resize(offset, length, path_length);

        for i in 0..path_length {
            let (element, is_index) = element_and_kind(path, path_offset + i)?;
            self.elements.set(offset + i, Some(element));
            self.is_index.set(offset + i, Some(is_index));
        }
        self.elements.ksort();
        Ok(())
    }

    /// `replaceByIndex($offset, $name)`: makes an element an index.
    pub fn replace_by_index(&mut self, offset: i64, name: Option<&str>) -> Result<(), Error> {
        self.replace_kind(offset, name, true)
    }

    /// `replaceByProperty($offset, $name)`: makes an element a property.
    pub fn replace_by_property(&mut self, offset: i64, name: Option<&str>) -> Result<(), Error> {
        self.replace_kind(offset, name, false)
    }

    fn replace_kind(
        &mut self,
        offset: i64,
        name: Option<&str>,
        is_index: bool,
    ) -> Result<(), Error> {
        if !self.has_element(offset) {
            return Err(Error::new(
                Class::OutOfBounds,
                format!("The offset \"{offset}\" is not within the property path."),
            ));
        }
        if let Some(name) = name {
            self.elements.set(offset, Some(name.to_owned()));
        }
        self.is_index.set(offset, Some(is_index));
        Ok(())
    }

    /// `getLength()`.
    pub fn get_length(&self) -> usize {
        self.elements.len()
    }

    /// `getPropertyPath()`: the path built, `None` when it is empty.
    pub fn get_property_path(&self) -> Result<Option<PropertyPath>, Error> {
        let path = self.to_string();
        if path.is_empty() {
            return Ok(None);
        }
        PropertyPath::new(&path).map(Some)
    }

    /// `resize($offset, $cutLength, $insertionLength)`: moves the elements
    /// after `offset` so that `insertion_length` elements fit where
    /// `cut_length` were.
    fn resize(&mut self, offset: i64, cut_length: i64, insertion_length: i64) {
        if insertion_length == cut_length {
            return;
        }

        let length = length_of(self.elements.len());

        if cut_length > insertion_length {
            let diff = cut_length - insertion_length;
            let new_length = length - diff;

            let mut i = offset;
            while i < new_length {
                self.shift(i, i + diff);
                i += 1;
            }

            self.elements.slice(i);
            self.is_index.slice(i);
        } else {
            let diff = insertion_length - cut_length;
            let new_length = length + diff;
            let index_after_insertion = offset + insertion_length;

            for i in length.max(index_after_insertion)..new_length {
                self.shift(i, i - diff);
            }

            let mut i = length - 1;
            while i >= index_after_insertion {
                self.shift(i, i - diff);
                i -= 1;
            }
        }
    }

    /// `$elements[$to] = $elements[$from]; $isIndex[$to] = $isIndex[$from];`
    /// (a missing entry reads as null).
    fn shift(&mut self, to: i64, from: i64) {
        let element = self.elements.get(from).cloned().flatten();
        let is_index = self.is_index.get(from).copied().flatten();
        self.elements.set(to, element);
        self.is_index.set(to, is_index);
    }
}

impl fmt::Display for PropertyPathBuilder {
    /// `__toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut string = String::new();
        for (offset, element) in self.elements.iter() {
            let element = element.as_deref().unwrap_or_default();
            if self.is_index.get(*offset).copied().flatten() == Some(true) {
                string.push('[');
                string.push_str(element);
                string.push(']');
                continue;
            } else if !string.is_empty() {
                string.push('.');
            }
            string.push_str(element);
        }
        f.write_str(&string)
    }
}
