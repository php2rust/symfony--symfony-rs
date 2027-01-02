//! Port of Symfony\Component\PropertyAccess\PropertyPathBuilder.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access PropertyPathBuilder.php

use std::fmt;
use std::ops::Range;

use crate::exception::{Class, Error};
use crate::property_path::{PropertyPath, PropertyPathInterface};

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

fn out_of_bounds(offset: i64) -> Error {
    Error::new(
        Class::OutOfBounds,
        format!("The offset \"{offset}\" is not within the property path."),
    )
}

/// Builds and changes property paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PropertyPathBuilder {
    elements: Vec<String>,
    is_index: Vec<bool>,
}

/// `getElement($path, $offset)`, with `$path->isIndex($offset)`: the
/// element as a path string writes it.
fn element_and_kind(
    path: &dyn PropertyPathInterface,
    offset: i64,
) -> Result<(String, bool), Error> {
    let mut element = path.get_element(offset)?;
    let is_index = path.is_index(offset)?;
    if !is_index {
        element = escape_property(&element);
    }
    if path.is_null_safe(offset)? {
        element.push('?');
    }
    Ok((element, is_index))
}

/// `escapeProperty($element)`.
fn escape_property(element: &str) -> String {
    let mut escaped = String::with_capacity(element.len());
    for c in element.chars() {
        if matches!(c, '.' | '[') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    if escaped.ends_with('\\') {
        escaped.push('\\');
    }
    escaped
}

/// The range `array_splice($array, $offset, $length)` takes out of an
/// array of `count` elements; a negative length counts from the end.
fn splice_range(count: usize, offset: usize, length: i64) -> Range<usize> {
    let size = usize::try_from(length.unsigned_abs()).unwrap_or(usize::MAX);
    let end = if length < 0 {
        count.saturating_sub(size)
    } else {
        offset.saturating_add(size).min(count)
    };
    offset..end.max(offset)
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
            self.elements.push(element);
            self.is_index.push(is_index);
        }
        Ok(())
    }

    /// `appendIndex($name)`.
    pub fn append_index(&mut self, name: &str) {
        self.elements.push(name.to_owned());
        self.is_index.push(true);
    }

    /// `appendProperty($name)`.
    pub fn append_property(&mut self, name: &str) {
        self.elements.push(name.to_owned());
        self.is_index.push(false);
    }

    /// The offset as an index of the elements, `None` when there is no
    /// such element.
    fn index_of(&self, offset: i64) -> Option<usize> {
        usize::try_from(offset)
            .ok()
            .filter(|&index| index < self.elements.len())
    }

    /// `remove($offset, $length)`: removes elements from the path.
    pub fn remove(&mut self, offset: i64, length: i64) -> Result<(), Error> {
        let index = self.index_of(offset).ok_or_else(|| out_of_bounds(offset))?;
        let range = splice_range(self.elements.len(), index, length);
        self.elements.drain(range.clone());
        self.is_index.drain(range);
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
        } else {
            offset
        };
        let index = self.index_of(offset).ok_or_else(|| {
            Error::new(
                Class::OutOfBounds,
                format!("The offset {offset} is not within the property path"),
            )
        })?;

        let path_length = if path_length == 0 {
            length_of(path.get_length()) - path_offset
        } else {
            path_length
        };

        let (elements, is_index): (Vec<_>, Vec<_>) = (0..path_length)
            .map(|i| element_and_kind(path, path_offset + i))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .unzip();

        let range = splice_range(self.elements.len(), index, length);
        self.elements.splice(range.clone(), elements);
        self.is_index.splice(range, is_index);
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
        let index = self.index_of(offset).ok_or_else(|| out_of_bounds(offset))?;
        if let Some(name) = name {
            name.clone_into(&mut self.elements[index]);
        } else if !is_index && self.is_index[index] {
            self.elements[index] = escape_property(&self.elements[index]);
        }
        self.is_index[index] = is_index;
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
}

impl fmt::Display for PropertyPathBuilder {
    /// `__toString()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut string = String::new();
        for (element, &is_index) in self.elements.iter().zip(&self.is_index) {
            if is_index {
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
