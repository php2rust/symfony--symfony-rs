//! Port of Symfony\Component\Form\FormErrorIterator.php.
//!
//! The iterator is an array of errors and nested iterators; iterate it
//! with [`FormErrorIterator::iter`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormErrorIterator.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use crate::exception::{Class, Error};
use crate::form_error::{CLASS as FORM_ERROR, FormErrorObject, FormErrorRef};
use crate::form_interface::{FormRef, form_object};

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

    /// The element as a PHP value.
    pub fn to_value(&self) -> Value {
        match self {
            Self::Error(error) => FormErrorObject::value(error),
            Self::Iterator(iterator) => iterator.to_value(),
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

/// `FormErrorIterator::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\FormErrorIterator";

/// A method of the object: its name and what it does.
type Method = (
    &'static str,
    fn(&FormErrorIteratorObject, &[Value]) -> Result<Value, Thrown>,
);

/// The methods that code can call by name.
const METHODS: &[Method] = &[
    ("__toString", |this, _| Ok(this.errors.to_string().into())),
    ("getForm", |this, _| Ok(form_object(&this.errors.form))),
    ("current", |this, _| {
        this.item()
            .map(ErrorItem::to_value)
            .ok_or_else(|| wrong_return("current", &format!("{FORM_ERROR}|{CLASS}"), "false"))
    }),
    ("next", |this, _| {
        this.move_to((this.position() + 1).min(this.errors.count()))
    }),
    ("key", |this, _| match this.item() {
        Some(_) => Ok(number(this.position())),
        None => Err(wrong_return("key", "int", "null")),
    }),
    ("valid", |this, _| Ok(this.item().is_some().into())),
    ("rewind", |this, _| this.move_to(0)),
    ("offsetExists", |this, arguments| {
        Ok(this.at(arguments).is_ok().into())
    }),
    ("offsetGet", |this, arguments| {
        this.at(arguments).map(|(_, item)| item.to_value())
    }),
    ("offsetSet", |this, _| refused(&this.errors.offset_set())),
    ("offsetUnset", |this, _| {
        refused(&this.errors.offset_unset())
    }),
    ("hasChildren", |this, _| {
        Ok(this.errors.has_children(this.position()).into())
    }),
    ("getChildren", |this, _| {
        this.errors
            .get_children(this.position())
            .map(FormErrorIterator::to_value)
            .map_err(|error| error.to_thrown())
    }),
    ("count", |this, _| Ok(number(this.errors.count()))),
    ("seek", |this, arguments| {
        let (position, _) = this.at(arguments)?;
        this.move_to(position)
    }),
    ("findByCodes", |this, arguments| {
        let codes: Vec<String> = match arguments.first() {
            Some(Value::Array(codes)) => codes.values().filter_map(text).collect(),
            code => code.and_then(text).into_iter().collect(),
        };
        let codes: Vec<&str> = codes.iter().map(String::as_str).collect();
        Ok(this.errors.find_by_codes(&codes).to_value())
    }),
];

fn text(value: &Value) -> Option<String> {
    Some(value.to_php_string()?.to_string_lossy().into_owned())
}

fn number(number: usize) -> Value {
    Value::Int(i64::try_from(number).unwrap_or(i64::MAX))
}

/// What a method throws that refuses each change.
fn refused(result: &Result<(), Error>) -> Result<Value, Thrown> {
    match result {
        Ok(()) => Ok(Value::Null),
        Err(error) => Err(error.to_thrown()),
    }
}

/// PHP's `TypeError` for a method at the end of the list.
fn wrong_return(method: &str, expected: &str, returned: &str) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{CLASS}::{method}(): Return value must be of type {expected}, {returned} returned"
        ),
        0,
    )
}

/// The iterator as a PHP object (`$view->vars['errors']`).
#[derive(Debug)]
pub struct FormErrorIteratorObject {
    errors: FormErrorIterator,
    /// The internal pointer of the array of errors.
    position: AtomicUsize,
}

impl FormErrorIteratorObject {
    fn position(&self) -> usize {
        self.position.load(Ordering::Relaxed)
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "the result of a method in `METHODS`"
    )]
    fn move_to(&self, position: usize) -> Result<Value, Thrown> {
        self.position.store(position, Ordering::Relaxed);
        Ok(Value::Null)
    }

    /// `current($this->errors)`.
    fn item(&self) -> Option<&ErrorItem> {
        self.errors.errors.get(self.position())
    }

    /// The element at the position that is the first argument.
    fn at(&self, arguments: &[Value]) -> Result<(usize, &ErrorItem), Thrown> {
        let offset = arguments.first().unwrap_or(&Value::Null);
        let position = match Key::from_value(offset) {
            Some(Key::Int(position)) => usize::try_from(position).ok(),
            _ => None,
        };
        position
            .and_then(|position| Some((position, self.errors.errors.get(position)?)))
            .ok_or_else(|| {
                let offset = text(offset).unwrap_or_default();
                Error::new(
                    Class::OutOfBounds,
                    format!("The offset {offset} does not exist."),
                )
                .to_thrown()
            })
    }
}

impl php2rs_compatibility_tools::value::PhpObject for FormErrorIteratorObject {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            CLASS,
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

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.errors.count()).unwrap_or(i64::MAX)))
    }

    fn to_php_string(&self) -> Option<php2rs_compatibility_tools::value::PhpString> {
        Some(php2rs_compatibility_tools::value::PhpString::from(
            self.errors.to_string(),
        ))
    }

    /// `foreach`: the errors and nested iterators, by position.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self
            .errors
            .iter()
            .enumerate()
            .map(|(position, item)| (number(position), item.to_value()))
            .collect()))
    }

    fn methods(&self) -> Vec<String> {
        METHODS.iter().map(|(name, _)| (*name).to_owned()).collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let (_, method) = METHODS
            .iter()
            .find(|(method, _)| method.eq_ignore_ascii_case(name))?;
        Some(method(self, arguments))
    }
}

impl FormErrorIterator {
    /// The iterator as a PHP value ([`FormErrorIteratorObject`]).
    pub fn to_value(&self) -> Value {
        Value::new_object(FormErrorIteratorObject {
            errors: self.clone(),
            position: AtomicUsize::new(0),
        })
    }
}

/// The iterator a PHP value holds ([`FormErrorIterator::to_value`]).
pub fn errors_of(value: &Value) -> Option<FormErrorIterator> {
    value
        .as_object()?
        .downcast_ref::<FormErrorIteratorObject>()
        .map(|object| object.errors.clone())
}
