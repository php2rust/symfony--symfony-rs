//! Port of Symfony\Component\Validator\ConstraintViolationList.php: a
//! list of violations with PHP array offsets (`unset()` leaves a hole,
//! `$list[10] = ...` adds offset 10).
//!
//! Violations are objects in PHP: the list holds shared references, so
//! the same violation can sit in several lists, as with `addAll()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator ConstraintViolationList.php ConstraintViolationListInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, ops};

use crate::constraint_violation::{ConstraintViolation, ViolationObject};
use crate::exception::{Class, Error};

/// A shared violation.
pub type ViolationRef = Arc<ConstraintViolation>;

/// `ConstraintViolationList`.
#[derive(Debug, Clone, Default)]
pub struct ConstraintViolationList {
    /// The violations by offset, in insertion order.
    violations: Vec<(i64, ViolationRef)>,
    /// The offset `$list[] = ...` uses next, as PHP's arrays count it.
    next: i64,
}

impl ConstraintViolationList {
    pub const fn new() -> Self {
        Self {
            violations: Vec::new(),
            next: 0,
        }
    }

    /// `new ConstraintViolationList($violations)`: the violations get the
    /// offsets 0, 1, 2, ...
    pub fn from_violations(violations: impl IntoIterator<Item = ViolationRef>) -> Self {
        let mut list = Self::new();
        for violation in violations {
            list.add(violation);
        }
        list
    }

    /// `createFromMessage($message)`.
    pub fn create_from_message(message: &str) -> Self {
        Self::from_violations([Arc::new(ConstraintViolation::new(
            message,
            Some(PhpString::from("")),
            PhpArray::new(),
            Value::Null,
            Some(String::new()),
            Value::Null,
        ))])
    }

    /// `__toString()`.
    pub fn to_php_string(&self) -> PhpString {
        let mut string = Vec::new();
        for (_, violation) in &self.violations {
            // A root that cannot be converted to a string throws in PHP;
            // such a root cannot be built here (roots are values).
            if let Ok(text) = violation.to_php_string() {
                string.extend_from_slice(text.as_bytes());
            }
            string.push(b'\n');
        }
        PhpString::from(string)
    }

    /// `add($violation)`: at the next integer offset.
    pub fn add(&mut self, violation: ViolationRef) {
        self.violations.push((self.next, violation));
        self.next += 1;
    }

    /// `add(new ConstraintViolation(...))`.
    pub fn push(&mut self, violation: ConstraintViolation) {
        self.add(Arc::new(violation));
    }

    /// `addAll($otherList)`.
    pub fn add_all(&mut self, other: &Self) {
        for violation in other.iter() {
            self.add(violation.clone());
        }
    }

    /// `get($offset)`.
    pub fn get(&self, offset: i64) -> Result<&ViolationRef, Error> {
        self.violations
            .iter()
            .find(|(at, _)| *at == offset)
            .map(|(_, violation)| violation)
            .ok_or_else(|| {
                Error::new(
                    Class::OutOfBounds,
                    format!("The offset \"{offset}\" does not exist."),
                )
            })
    }

    /// `has($offset)`.
    pub fn has(&self, offset: i64) -> bool {
        self.violations.iter().any(|(at, _)| *at == offset)
    }

    /// `set($offset, $violation)`.
    pub fn set(&mut self, offset: i64, violation: ViolationRef) {
        match self.violations.iter_mut().find(|(at, _)| *at == offset) {
            Some(slot) => slot.1 = violation,
            None => self.violations.push((offset, violation)),
        }
        if offset >= self.next {
            self.next = offset.saturating_add(1);
        }
    }

    /// `remove($offset)`.
    pub fn remove(&mut self, offset: i64) {
        self.violations.retain(|(at, _)| *at != offset);
    }

    /// `getIterator()`: the violations in order.
    pub fn iter(&self) -> impl Iterator<Item = &ViolationRef> {
        self.violations.iter().map(|(_, violation)| violation)
    }

    /// The violations with their offsets.
    pub fn entries(&self) -> impl Iterator<Item = (i64, &ViolationRef)> {
        self.violations
            .iter()
            .map(|(offset, violation)| (*offset, violation))
    }

    /// `count()`.
    pub const fn count(&self) -> usize {
        self.violations.len()
    }

    /// `count() === 0`.
    pub const fn is_empty(&self) -> bool {
        self.violations.is_empty()
    }

    /// `findByCodes($codes)`.
    #[must_use]
    pub fn find_by_codes(&self, codes: &[&str]) -> Self {
        Self::from_violations(
            self.iter()
                .filter(|violation| {
                    violation
                        .get_code()
                        .is_some_and(|code| codes.contains(&code))
                })
                .cloned(),
        )
    }
}

/// `==`: the same offsets with equal violations.
impl PartialEq for ConstraintViolationList {
    fn eq(&self, other: &Self) -> bool {
        self.violations.len() == other.violations.len()
            && self
                .violations
                .iter()
                .zip(&other.violations)
                .all(|((a, x), (b, y))| a == b && x == y)
    }
}

impl<'a> IntoIterator for &'a ConstraintViolationList {
    type Item = &'a ViolationRef;
    type IntoIter = Box<dyn Iterator<Item = &'a ViolationRef> + 'a>;

    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}

/// `ConstraintViolationList::class`.
pub const CLASS: &str = "Symfony\\Component\\Validator\\ConstraintViolationList";

/// The methods of a [`ListObject`] that only read the list.
const LIST_METHODS: [&str; 6] = [
    "count",
    "has",
    "get",
    "offsetExists",
    "offsetGet",
    "__toString",
];

/// A list as a PHP object (what a normalizer receives): `foreach` gives
/// the violations as [`ViolationObject`]s by offset, `count()` their
/// number, and `(string)` its `__toString()`. [`ListObject::of`] gives
/// the list back.
///
/// [`ViolationObject`]: crate::constraint_violation::ViolationObject
#[derive(Debug, Clone)]
pub struct ListObject(pub ConstraintViolationList);

impl ListObject {
    /// The list as a PHP value.
    pub fn value(list: ConstraintViolationList) -> Value {
        Value::new_object(Self(list))
    }

    /// The list a PHP value holds ([`ListObject::value`]).
    pub fn of(value: &Value) -> Option<&ConstraintViolationList> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| &object.0)
    }
}

impl php2rs_compatibility_tools::value::PhpObject for ListObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [
            CLASS,
            "Symfony\\Component\\Validator\\ConstraintViolationListInterface",
            "Traversable",
            "IteratorAggregate",
            "Countable",
            "ArrayAccess",
            "Stringable",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(self.0.to_php_string())
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn methods(&self) -> Vec<String> {
        LIST_METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let offset = arguments.first().map_or(0, ops::to_int);
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "count" => self.php_count()?.map(Value::Int),
            "has" | "offsetexists" => Ok(self.0.has(offset).into()),
            "get" | "offsetget" => match self.0.get(offset) {
                Ok(violation) => Ok(ViolationObject::value(Arc::clone(violation))),
                Err(error) => Err(error.to_thrown()),
            },
            "__tostring" => Ok(self.0.to_php_string().into()),
            _ => return None,
        })
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        self.call_method("offsetGet", std::slice::from_ref(offset))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(self.0.has(ops::to_int(offset))))
    }

    fn php_count(&self) -> Option<Result<i64, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(i64::try_from(self.0.count()).unwrap_or(i64::MAX)))
    }

    fn traverse(
        &self,
    ) -> Option<Result<Vec<(Value, Value)>, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(self
            .0
            .entries()
            .map(|(offset, violation)| {
                (
                    Value::Int(offset),
                    crate::constraint_violation::ViolationObject::value(Arc::clone(violation)),
                )
            })
            .collect()))
    }
}
