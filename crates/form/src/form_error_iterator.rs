//! Port of Symfony\Component\Form\FormErrorIterator.php.
//!
//! The iterator is an array of errors and nested iterators; iterate it
//! with [`FormErrorIterator::iter`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormErrorIterator.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::{Class, Error};
use crate::form_error::FormErrorRef;
use crate::form_interface::FormRef;

/// One element: an error, or the errors of a child form.
#[derive(Debug, Clone)]
pub enum ErrorItem {
    /// A `FormError`.
    Error(FormErrorRef),
    /// A nested `FormErrorIterator`.
    Iterator(FormErrorIterator),
}

impl ErrorItem {
    /// The error, for an error.
    pub fn error(&self) -> Option<&FormErrorRef> {
        match self {
            Self::Error(error) => Some(error),
            Self::Iterator(_) => None,
        }
    }
}

impl From<FormErrorRef> for ErrorItem {
    fn from(error: FormErrorRef) -> Self {
        Self::Error(error)
    }
}

/// `FormErrorIterator`: the errors of a form.
#[derive(Clone)]
pub struct FormErrorIterator {
    form: FormRef,
    errors: Vec<ErrorItem>,
}

impl std::fmt::Debug for FormErrorIterator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormErrorIterator")
            .field("form", &self.form.get_name())
            .field("errors", &self.errors)
            .finish()
    }
}

/// `FormErrorIterator::INDENTATION`.
pub const INDENTATION: &str = "    ";

/// `rtrim(INDENTATION.str_replace("\n", "\n".INDENTATION, $string), ' ')`.
fn indent(string: &str) -> String {
    let indented = format!(
        "{INDENTATION}{}",
        string.replace('\n', &format!("\n{INDENTATION}"))
    );
    indented.trim_end_matches(' ').to_owned()
}

impl FormErrorIterator {
    /// `new FormErrorIterator($form, $errors)`.
    pub fn new(form: FormRef, errors: Vec<ErrorItem>) -> Self {
        Self { form, errors }
    }

    /// `getForm()`.
    pub fn get_form(&self) -> &FormRef {
        &self.form
    }

    /// The errors and nested iterators, in order.
    pub fn iter(&self) -> std::slice::Iter<'_, ErrorItem> {
        self.errors.iter()
    }

    /// `count()`.
    pub fn count(&self) -> usize {
        self.errors.len()
    }

    /// `offsetExists($position)`.
    pub fn offset_exists(&self, position: usize) -> bool {
        position < self.errors.len()
    }

    /// `offsetGet($position)`.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for a position without an element.
    pub fn offset_get(&self, position: usize) -> Result<&ErrorItem, Error> {
        self.errors.get(position).ok_or_else(|| {
            Error::new(
                Class::OutOfBounds,
                format!("The offset {position} does not exist."),
            )
        })
    }

    /// `offsetSet()`.
    ///
    /// # Errors
    ///
    /// Always: `BadMethodCallException`.
    #[expect(clippy::unused_self, reason = "an instance method in PHP")]
    pub fn offset_set(&self) -> Result<(), Error> {
        Err(Error::new(
            Class::BadMethodCall,
            "The iterator doesn't support modification of elements.",
        ))
    }

    /// `offsetUnset()`.
    ///
    /// # Errors
    ///
    /// Always: `BadMethodCallException`.
    pub fn offset_unset(&self) -> Result<(), Error> {
        self.offset_set()
    }

    /// `seek($position)` then `current()`.
    ///
    /// # Errors
    ///
    /// `OutOfBoundsException` for a position without an element.
    pub fn seek(&self, position: usize) -> Result<&ErrorItem, Error> {
        self.offset_get(position)
    }

    /// `hasChildren()` at `position`.
    pub fn has_children(&self, position: usize) -> bool {
        matches!(self.errors.get(position), Some(ErrorItem::Iterator(_)))
    }

    /// `getChildren()` at `position`.
    ///
    /// # Errors
    ///
    /// `LogicException` when the element is not an iterator.
    pub fn get_children(&self, position: usize) -> Result<&Self, Error> {
        match self.errors.get(position) {
            Some(ErrorItem::Iterator(children)) => Ok(children),
            _ => Err(Error::new(
                Class::Logic,
                "The current element is not iterable. Use \"Symfony\\Component\\Form\\FormErrorIterator::current()\" to get the current element.",
            )),
        }
    }

    /// `findByCodes($codes)`: the errors whose cause is a
    /// `ConstraintViolation` with one of the codes.
    #[must_use]
    pub fn find_by_codes(&self, codes: &[&str]) -> Self {
        let has_code = |error: &FormErrorRef| {
            error.get_cause().as_object().is_some_and(|object| {
                object.instance_of("Symfony\\Component\\Validator\\ConstraintViolation")
                    && object
                        .call_method("getCode", &[])
                        .and_then(Result::ok)
                        .and_then(|code| code.to_php_string())
                        .is_some_and(|code| codes.iter().any(|c| code.as_bytes() == c.as_bytes()))
            })
        };
        let errors = self
            .errors
            .iter()
            .filter_map(|item| match item {
                ErrorItem::Iterator(iterator) => {
                    let children = iterator.find_by_codes(codes);
                    (!children.errors.is_empty()).then_some(ErrorItem::Iterator(children))
                }
                ErrorItem::Error(error) => has_code(error).then(|| item.clone()),
            })
            .collect();
        Self::new(Arc::clone(&self.form), errors)
    }
}

impl std::fmt::Display for FormErrorIterator {
    /// `__toString()`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for item in &self.errors {
            match item {
                ErrorItem::Error(error) => writeln!(f, "ERROR: {}", error.get_message())?,
                ErrorItem::Iterator(iterator) => {
                    writeln!(f, "{}:", iterator.form.get_name())?;
                    f.write_str(&indent(&iterator.to_string()))?;
                }
            }
        }
        Ok(())
    }
}

impl<'a> IntoIterator for &'a FormErrorIterator {
    type Item = &'a ErrorItem;
    type IntoIter = std::slice::Iter<'a, ErrorItem>;

    fn into_iter(self) -> Self::IntoIter {
        self.errors.iter()
    }
}

/// The iterator as a PHP object (`$view->vars['errors']`).
#[derive(Debug, Clone)]
pub struct FormErrorIteratorObject(pub FormErrorIterator);

impl php2rs_compatibility_tools::value::PhpObject for FormErrorIteratorObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\FormErrorIterator"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            "Symfony\\Component\\Form\\FormErrorIterator",
            "RecursiveIterator",
            "Iterator",
            "Traversable",
            "SeekableIterator",
            "ArrayAccess",
            "Countable",
            "Stringable",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn php_count(&self) -> Option<Result<i64, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(i64::try_from(self.0.count()).unwrap_or(i64::MAX)))
    }

    fn to_php_string(&self) -> Option<php2rs_compatibility_tools::value::PhpString> {
        Some(php2rs_compatibility_tools::value::PhpString::from(
            self.0.to_string(),
        ))
    }

    /// `foreach`: the errors and nested iterators, by position.
    fn traverse(
        &self,
    ) -> Option<Result<Vec<(Value, Value)>, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(self
            .0
            .iter()
            .enumerate()
            .map(|(position, item)| {
                let value = match item {
                    ErrorItem::Error(error) => crate::form_error::FormErrorObject::value(error),
                    ErrorItem::Iterator(iterator) => iterator.to_value(),
                };
                (
                    Value::Int(i64::try_from(position).unwrap_or(i64::MAX)),
                    value,
                )
            })
            .collect()))
    }
}

impl FormErrorIterator {
    /// The iterator as a PHP value ([`FormErrorIteratorObject`]).
    pub fn to_value(&self) -> Value {
        Value::new_object(FormErrorIteratorObject(self.clone()))
    }
}

/// The iterator a PHP value holds ([`FormErrorIterator::to_value`]).
pub fn errors_of(value: &Value) -> Option<FormErrorIterator> {
    value
        .as_object()?
        .downcast_ref::<FormErrorIteratorObject>()
        .map(|object| object.0.clone())
}
