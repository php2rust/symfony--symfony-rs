//! Port of Symfony\Component\PropertyAccess\PropertyPath.php, with
//! `PropertyPathInterface`, `PropertyPathIteratorInterface` and
//! `PropertyPathIterator`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access PropertyPath.php PropertyPathInterface.php PropertyPathIterator.php PropertyPathIteratorInterface.php

use std::fmt;

use php_value::{PhpArray, PhpObject, PhpString, Value};

use crate::exception::{Class, Error};

/// `PropertyPathInterface`: a sequence of property names and array
/// indices.
pub trait PropertyPathInterface: fmt::Debug + Send + Sync {
    /// `__toString()`.
    fn to_path_string(&self) -> String;

    /// `getLength()`.
    fn get_length(&self) -> usize;

    /// `getParent()`: the path without its last element, `None` for a
    /// path of one element.
    fn get_parent(&self) -> Option<Box<dyn PropertyPathInterface>>;

    /// `getElements()`.
    fn get_elements(&self) -> Vec<String>;

    /// `getElement($index)`.
    fn get_element(&self, index: i64) -> Result<String, Error>;

    /// `isProperty($index)`.
    fn is_property(&self, index: i64) -> Result<bool, Error>;

    /// `isIndex($index)`.
    fn is_index(&self, index: i64) -> Result<bool, Error>;

    /// `isNullSafe($index)`.
    fn is_null_safe(&self, index: i64) -> Result<bool, Error>;

    /// The path as a [`PropertyPath`] when it is one (PHP's `instanceof
    /// PropertyPath`), `None` for any other implementation.
    fn as_property_path(&self) -> Option<&PropertyPath> {
        None
    }
}

/// A property path parsed from a string such as `children[0].name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyPath {
    elements: Vec<String>,
    length: usize,
    is_index: Vec<bool>,
    is_null_safe: Vec<bool>,
    path_as_string: String,
}

/// `PropertyPath::SINGULAR_SEPARATOR`: the character between the plural
/// and singular of an element.
pub const SINGULAR_SEPARATOR: &str = "|";

fn out_of_bounds(index: i64) -> Error {
    Error::new(
        Class::OutOfBounds,
        format!("The index \"{index}\" is not within the property path."),
    )
}

/// `$list[$index]` for a PHP int index.
fn at<T>(list: &[T], index: i64) -> Option<&T> {
    usize::try_from(index).ok().and_then(|i| list.get(i))
}

/// One element matched at the start of `remaining`: (the whole match, a
/// property name or `None`, an index or `None`, the rest).
type Matched<'a> = (&'a [u8], Option<&'a [u8]>, Option<&'a [u8]>, &'a [u8]);

/// `(?:[^\\.\[]|\\.)++` at the start of `s`: the length matched.
fn property_name_length(s: &[u8]) -> usize {
    let mut i = 0;
    loop {
        match s.get(i) {
            Some(b'\\') => match s.get(i + 1) {
                // `.` matches any byte but a newline (no /s)
                Some(&next) if next != b'\n' => i += 2,
                _ => return i,
            },
            Some(b'.' | b'[') | None => return i,
            Some(_) => i += 1,
        }
    }
}

/// `(.*)`: up to the first newline.
fn rest(s: &[u8]) -> &[u8] {
    match s.iter().position(|&b| b == b'\n') {
        Some(end) => &s[..end],
        None => s,
    }
}

/// `^(((?:[^\\.\[]|\\.)++)|\[([^\]]++)\])(.*)` (the first element) or
/// `^(\.((?:[^\\.\[]|\\.)++)|\[([^\]]++)\])(.*)` (the others).
fn match_element(remaining: &[u8], first: bool) -> Option<Matched<'_>> {
    if remaining.first() == Some(&b'[') {
        let length = remaining[1..].iter().take_while(|&&b| b != b']').count();
        if length > 0 && remaining.get(1 + length) == Some(&b']') {
            let whole = &remaining[..length + 2];
            return Some((
                whole,
                None,
                Some(&remaining[1..=length]),
                rest(&remaining[length + 2..]),
            ));
        }
        return None;
    }
    let start = if first {
        0
    } else if remaining.first() == Some(&b'.') {
        1
    } else {
        return None;
    };
    let length = property_name_length(&remaining[start..]);
    if length == 0 {
        return None;
    }
    let end = start + length;
    Some((
        &remaining[..end],
        Some(&remaining[start..end]),
        None,
        rest(&remaining[end..]),
    ))
}

/// `preg_replace('/\\\([.[])/', '$1', $element)`.
fn unescape(element: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(element.len());
    let mut i = 0;
    while i < element.len() {
        if element[i] == b'\\' && matches!(element.get(i + 1), Some(b'.' | b'[')) {
            out.push(element[i + 1]);
            i += 2;
        } else {
            out.push(element[i]);
            i += 1;
        }
    }
    out
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl PropertyPath {
    /// `new PropertyPath($propertyPath)`.
    pub fn new(property_path: &str) -> Result<Self, Error> {
        if property_path.is_empty() {
            return Err(Error::new(
                Class::InvalidPropertyPath,
                "The property path should not be empty.",
            ));
        }

        let mut path = Self {
            elements: Vec::new(),
            length: 0,
            is_index: Vec::new(),
            is_null_safe: Vec::new(),
            path_as_string: property_path.to_owned(),
        };
        let mut position = 0;
        let mut remaining = property_path.as_bytes();
        let mut first = true;

        while let Some((whole, property, index, rest)) = match_element(remaining, first) {
            let mut element = if let Some(property) = property {
                path.is_index.push(false);
                property.to_vec()
            } else {
                path.is_index.push(true);
                index.unwrap_or_default().to_vec()
            };

            // Mark as optional when last character is "?".
            if element.last() == Some(&b'?') {
                path.is_null_safe.push(true);
                element.pop();
            } else {
                path.is_null_safe.push(false);
            }

            let mut element = unescape(&element);
            if element.last() == Some(&b'\\') {
                element.pop();
            }
            path.elements.push(text(&element));

            position += whole.len();
            remaining = rest;
            first = false;
        }

        if let Some(&token) = remaining.first() {
            return Err(Error::new(
                Class::InvalidPropertyPath,
                format!(
                    "Could not parse property path \"{property_path}\". Unexpected token \"{}\" at position {position}.",
                    text(&[token])
                ),
            ));
        }

        path.length = path.elements.len();
        Ok(path)
    }

    /// `getIterator()`.
    pub fn get_iterator(&self) -> PropertyPathIterator<'_> {
        PropertyPathIterator::new(self)
    }

    /// `PropertyPath::append($basePath, $subPath)`.
    pub fn append(base_path: &str, sub_path: &str) -> String {
        if sub_path.is_empty() {
            return base_path.to_owned();
        }
        if sub_path.starts_with('[') {
            return format!("{base_path}{sub_path}");
        }
        if base_path.is_empty() {
            return sub_path.to_owned();
        }
        format!("{base_path}.{sub_path}")
    }

    /// `getParent()` as a [`PropertyPath`].
    pub fn parent(&self) -> Option<Self> {
        if self.length <= 1 {
            return None;
        }
        let mut parent = self.clone();
        parent.length -= 1;
        let cut = self
            .path_as_string
            .rfind('.')
            .unwrap_or(0)
            .max(self.path_as_string.rfind('[').unwrap_or(0));
        parent.path_as_string.truncate(cut);
        parent.elements.pop();
        parent.is_index.pop();
        parent.is_null_safe.pop();
        Some(parent)
    }
}

impl fmt::Display for PropertyPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path_as_string)
    }
}

impl PropertyPath {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\PropertyAccess\\PropertyPath";

    /// The path as a PHP object value (`new PropertyPath(...)`).
    pub fn object(self) -> Value {
        Value::new_object(self)
    }
}

/// A `PropertyPath` is a PHP object, so option arrays can hold one.
impl PhpObject for PropertyPath {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            Self::CLASS,
            "Symfony\\Component\\PropertyAccess\\PropertyPathInterface",
            "IteratorAggregate",
            "Traversable",
            "Stringable",
        ]
        .iter()
        .any(|name| class.eq_ignore_ascii_case(name))
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "elements",
            Value::from(PhpArray::list(
                self.elements.iter().map(|e| Value::from(e.as_str())),
            )),
        );
        properties.insert(
            "length",
            Value::Int(i64::try_from(self.length).unwrap_or(i64::MAX)),
        );
        properties.insert(
            "isIndex",
            Value::from(PhpArray::list(
                self.is_index.iter().map(|b| Value::Bool(*b)),
            )),
        );
        properties.insert(
            "isNullSafe",
            Value::from(PhpArray::list(
                self.is_null_safe.iter().map(|b| Value::Bool(*b)),
            )),
        );
        properties.insert("pathAsString", Value::from(self.path_as_string.as_str()));
        properties
    }

    /// `__toString()`.
    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.path_as_string.as_str()))
    }
}

impl PropertyPathInterface for PropertyPath {
    fn to_path_string(&self) -> String {
        self.path_as_string.clone()
    }

    fn get_length(&self) -> usize {
        self.length
    }

    fn get_parent(&self) -> Option<Box<dyn PropertyPathInterface>> {
        self.parent()
            .map(|p| Box::new(p) as Box<dyn PropertyPathInterface>)
    }

    fn get_elements(&self) -> Vec<String> {
        self.elements.clone()
    }

    fn get_element(&self, index: i64) -> Result<String, Error> {
        at(&self.elements, index)
            .cloned()
            .ok_or_else(|| out_of_bounds(index))
    }

    fn is_property(&self, index: i64) -> Result<bool, Error> {
        at(&self.is_index, index)
            .map(|i| !i)
            .ok_or_else(|| out_of_bounds(index))
    }

    fn is_index(&self, index: i64) -> Result<bool, Error> {
        at(&self.is_index, index)
            .copied()
            .ok_or_else(|| out_of_bounds(index))
    }

    fn is_null_safe(&self, index: i64) -> Result<bool, Error> {
        at(&self.is_null_safe, index)
            .copied()
            .ok_or_else(|| out_of_bounds(index))
    }

    fn as_property_path(&self) -> Option<&PropertyPath> {
        Some(self)
    }
}

/// `PropertyPathIterator`: the elements of a path, with whether each one
/// is an index or a property (`PropertyPathIteratorInterface`).
#[derive(Debug)]
pub struct PropertyPathIterator<'a> {
    path: &'a dyn PropertyPathInterface,
    elements: Vec<String>,
    key: usize,
}

impl<'a> PropertyPathIterator<'a> {
    pub fn new(path: &'a dyn PropertyPathInterface) -> Self {
        Self {
            path,
            elements: path.get_elements(),
            key: 0,
        }
    }

    /// `valid()`.
    pub fn valid(&self) -> bool {
        self.key < self.elements.len()
    }

    /// `key()`.
    pub const fn key(&self) -> usize {
        self.key
    }

    /// `current()`.
    pub fn current(&self) -> Option<&str> {
        self.elements.get(self.key).map(String::as_str)
    }

    /// `next()`.
    pub const fn next(&mut self) {
        self.key += 1;
    }

    fn position(&self) -> i64 {
        i64::try_from(self.key).unwrap_or(i64::MAX)
    }

    /// `rewind()`.
    pub const fn rewind(&mut self) {
        self.key = 0;
    }

    /// `isIndex()`: whether the current element is an index.
    pub fn is_index(&self) -> Result<bool, Error> {
        self.path.is_index(self.position())
    }

    /// `isProperty()`: whether the current element is a property.
    pub fn is_property(&self) -> Result<bool, Error> {
        self.path.is_property(self.position())
    }
}
