//! Port of Symfony\Component\Form\Extension\Validator\ViolationMapper\ViolationPath.php,
//! with `ViolationPathIterator`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/ViolationMapper/ViolationPath.php Extension/Validator/ViolationMapper/ViolationPathIterator.php

use std::fmt;
use std::fmt::Write as _;

use symfony_property_access::property_path::{PropertyPath, PropertyPathInterface};

use crate::exception::{Class, Error};

/// `ViolationPath`: the path of a violation (`children[address].data.street`)
/// as the form elements (`children[...]`) and the data elements after
/// `data`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViolationPath {
    elements: Vec<String>,
    is_index: Vec<bool>,
    maps_form: Vec<bool>,
    path_as_string: String,
}

fn out_of_bounds(index: i64) -> Error {
    Error::new(
        Class::OutOfBounds,
        format!("The index \"{index}\" is not within the violation path."),
    )
}

/// `$list[$index]` for a PHP int index.
fn at<T: Copy>(list: &[T], index: i64) -> Result<T, Error> {
    usize::try_from(index)
        .ok()
        .and_then(|i| list.get(i).copied())
        .ok_or_else(|| out_of_bounds(index))
}

/// A property-access error as the form component passes it on.
fn from_property_access(error: &symfony_property_access::exception::Error) -> Error {
    Error::php(error.to_thrown())
}

impl ViolationPath {
    /// `new ViolationPath($violationPath)`.
    ///
    /// # Errors
    ///
    /// What `new PropertyPath($violationPath)` throws for an invalid path.
    pub fn new(violation_path: &str) -> Result<Self, Error> {
        let path = PropertyPath::new(violation_path).map_err(|e| from_property_access(&e))?;
        let elements = path.get_elements();
        let is_index = |i: usize| path.is_index(i64::try_from(i).unwrap_or(i64::MAX)) == Ok(true);
        let is_property =
            |i: usize| path.is_property(i64::try_from(i).unwrap_or(i64::MAX)) == Ok(true);
        let mut this = Self {
            elements: Vec::new(),
            is_index: Vec::new(),
            maps_form: Vec::new(),
            path_as_string: String::new(),
        };
        let l = elements.len();
        let mut data = false;
        let mut i = 0;
        while i < l {
            if data {
                // Already after the "data" element: pick everything as is.
                this.push_data(&elements[i], is_index(i));
            } else if elements[i] == "children" && is_property(i) {
                // Skip element "children"
                i += 1;
                // Next element must exist and must be an index, otherwise
                // this is the end of the path.
                if i >= l || !is_index(i) {
                    break;
                }
                // All the following index items are children and
                // grand-children.
                while i < l && is_index(i) {
                    this.push_form(&elements[i]);
                    i += 1;
                }
                // The last element above did not match.
                continue;
            } else if elements[i] == "data" && is_property(i) {
                // Skip element "data"
                i += 1;
                if i >= l {
                    break;
                }
                this.push_data(&elements[i], is_index(i));
                data = true;
            } else {
                // Neither "children" nor "data": the end of the path.
                break;
            }
            i += 1;
        }
        this.build_string();
        Ok(this)
    }

    /// Adds an element of the data (a property or an index).
    fn push_data(&mut self, element: &str, is_index: bool) {
        self.elements.push(element.to_owned());
        self.is_index.push(is_index);
        self.maps_form.push(false);
    }

    /// Adds the index of a child form (`children[...]`).
    fn push_form(&mut self, element: &str) {
        self.elements.push(element.to_owned());
        self.is_index.push(true);
        self.maps_form.push(true);
    }

    /// `getLength()`.
    pub fn get_length(&self) -> usize {
        self.elements.len()
    }

    /// `getParent()`: `None` for a path of at most one element.
    #[must_use]
    pub fn get_parent(&self) -> Option<Self> {
        if self.elements.len() <= 1 {
            return None;
        }
        let mut parent = self.clone();
        parent.elements.pop();
        parent.is_index.pop();
        parent.maps_form.pop();
        parent.build_string();
        Some(parent)
    }

    /// `getElements()`.
    pub fn get_elements(&self) -> &[String] {
        &self.elements
    }

    /// `getElement($index)`.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for an index outside the path.
    pub fn get_element(&self, index: i64) -> Result<&str, Error> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.elements.get(i))
            .map(String::as_str)
            .ok_or_else(|| out_of_bounds(index))
    }

    /// `isProperty($index)`.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for an index outside the path.
    pub fn is_property(&self, index: i64) -> Result<bool, Error> {
        at(&self.is_index, index).map(|is_index| !is_index)
    }

    /// `isIndex($index)`.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for an index outside the path.
    pub fn is_index(&self, index: i64) -> Result<bool, Error> {
        at(&self.is_index, index)
    }

    /// `mapsForm($index)`: whether the element is a child form
    /// (`children[...]`).
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for an index outside the path.
    pub fn maps_form(&self, index: i64) -> Result<bool, Error> {
        at(&self.maps_form, index)
    }

    /// `getIterator()`.
    pub fn get_iterator(&self) -> ViolationPathIterator<'_> {
        ViolationPathIterator { path: self, key: 0 }
    }

    fn build_string(&mut self) {
        let mut string = String::new();
        let mut data = false;
        for (index, element) in self.elements.iter().enumerate() {
            if self.maps_form[index] {
                let _ = write!(string, ".children[{element}]");
            } else if !data {
                if self.is_index[index] {
                    let _ = write!(string, ".data[{element}]");
                } else {
                    let _ = write!(string, ".data.{element}");
                }
                data = true;
            } else if self.is_index[index] {
                let _ = write!(string, "[{element}]");
            } else {
                let _ = write!(string, ".{element}");
            }
        }
        // remove the leading dot
        string
            .strip_prefix('.')
            .unwrap_or(&string)
            .clone_into(&mut self.path_as_string);
    }
}

impl fmt::Display for ViolationPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path_as_string)
    }
}

impl PropertyPathInterface for ViolationPath {
    fn to_path_string(&self) -> String {
        self.path_as_string.clone()
    }

    fn get_length(&self) -> usize {
        self.elements.len()
    }

    fn get_parent(&self) -> Option<Box<dyn PropertyPathInterface>> {
        Self::get_parent(self).map(|parent| Box::new(parent) as Box<dyn PropertyPathInterface>)
    }

    fn get_elements(&self) -> Vec<String> {
        self.elements.clone()
    }

    fn get_element(&self, index: i64) -> Result<String, symfony_property_access::exception::Error> {
        Self::get_element(self, index)
            .map(str::to_owned)
            .map_err(|e| symfony_property_access::exception::Error::php(e.to_thrown()))
    }

    fn is_property(&self, index: i64) -> Result<bool, symfony_property_access::exception::Error> {
        Self::is_property(self, index)
            .map_err(|e| symfony_property_access::exception::Error::php(e.to_thrown()))
    }

    fn is_index(&self, index: i64) -> Result<bool, symfony_property_access::exception::Error> {
        Self::is_index(self, index)
            .map_err(|e| symfony_property_access::exception::Error::php(e.to_thrown()))
    }

    fn is_null_safe(&self, _index: i64) -> Result<bool, symfony_property_access::exception::Error> {
        Ok(false)
    }
}

/// `ViolationPathIterator`: a `PropertyPathIterator` that also tells
/// whether the current element maps a form.
#[derive(Debug)]
pub struct ViolationPathIterator<'a> {
    path: &'a ViolationPath,
    key: usize,
}

impl ViolationPathIterator<'_> {
    /// `valid()`.
    pub fn valid(&self) -> bool {
        self.key < self.path.elements.len()
    }

    /// `key()`.
    pub const fn key(&self) -> usize {
        self.key
    }

    /// `current()`.
    pub fn current(&self) -> Option<&str> {
        self.path.elements.get(self.key).map(String::as_str)
    }

    /// `next()`.
    pub const fn next(&mut self) {
        self.key += 1;
    }

    /// `rewind()`.
    pub const fn rewind(&mut self) {
        self.key = 0;
    }

    /// `mapsForm()`: whether the current element maps a form.
    pub fn maps_form(&self) -> bool {
        self.path.maps_form.get(self.key).copied().unwrap_or(false)
    }
}
