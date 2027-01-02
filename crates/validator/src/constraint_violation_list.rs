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

use std::sync::{Arc, PoisonError, RwLock};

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

/// The methods of a [`ListObject`].
const LIST_METHODS: [&str; 13] = [
    "add",
    "addAll",
    "count",
    "get",
    "has",
    "set",
    "remove",
    "offsetExists",
    "offsetGet",
    "offsetSet",
    "offsetUnset",
    "findByCodes",
    "__toString",
];

/// A list as a PHP object (what a normalizer receives): `foreach` gives
/// the violations as [`ViolationObject`]s by offset, `count()` their
/// number, and `(string)` its `__toString()`. PHP code can change the list
/// (`add()`, `$list[] = $violation`). [`ListObject::of`] gives the list
/// back.
///
/// [`ViolationObject`]: crate::constraint_violation::ViolationObject
#[derive(Debug)]
pub struct ListObject(RwLock<ConstraintViolationList>);

impl ListObject {
    /// The list as a PHP value.
    pub fn value(list: ConstraintViolationList) -> Value {
        Value::new_object(Self(RwLock::new(list)))
    }

    /// `new ConstraintViolationList($violations)`. An entry that is no
    /// [`ViolationObject`] is left out.
    #[must_use]
    pub fn construct(arguments: &[Value]) -> Value {
        let violations = arguments.first().and_then(Value::as_array);
        let violations = violations.into_iter().flat_map(PhpArray::values);
        let violations = violations.filter_map(ViolationObject::of);
        Self::value(ConstraintViolationList::from_violations(violations))
    }

    /// The list a PHP value holds ([`ListObject::value`]), as it is now.
    pub fn of(value: &Value) -> Option<ConstraintViolationList> {
        value.as_object()?.downcast_ref().map(Self::list)
    }

    fn list(&self) -> ConstraintViolationList {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn change(&self, change: impl FnOnce(&mut ConstraintViolationList)) -> Value {
        change(&mut self.0.write().unwrap_or_else(PoisonError::into_inner));
        Value::Null
    }

    /// The methods that change the list; `None` for another method.
    fn write(&self, method: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let first = arguments.first().unwrap_or(&Value::Null);
        let offset = || ops::to_int(first);
        let violation = |index: usize, method: &str| {
            let given = arguments.get(index).unwrap_or(&Value::Null);
            ViolationObject::of(given).ok_or_else(|| wrong_argument(method, index, given))
        };
        Some(match method {
            "add" => violation(0, "add").map(|added| self.change(|list| list.add(added))),
            "addall" => {
                let Some(other) = Self::of(first) else {
                    return Some(Err(wrong_argument("addAll", 0, first)));
                };
                Ok(self.change(|list| list.add_all(&other)))
            }
            "set" => violation(1, "set").map(|set| self.change(|list| list.set(offset(), set))),
            "offsetset" if first.is_null() => {
                violation(1, "add").map(|added| self.change(|list| list.add(added)))
            }
            "offsetset" => {
                violation(1, "set").map(|set| self.change(|list| list.set(offset(), set)))
            }
            "remove" | "offsetunset" => Ok(self.change(|list| list.remove(offset()))),
            _ => return None,
        })
    }
}

/// The `TypeError` for the argument at `index` of `$method`.
fn wrong_argument(method: &str, index: usize, given: &Value) -> Thrown {
    let (name, interface) = match method {
        "addAll" => ("otherList", "ConstraintViolationListInterface"),
        _ => ("violation", "ConstraintViolationInterface"),
    };
    let given = given
        .as_object()
        .map_or_else(|| given.debug_type(), |object| object.class().to_owned());
    let message = format!(
        "{CLASS}::{method}(): Argument #{} (${name}) must be of type Symfony\\Component\\Validator\\{interface}, {given} given",
        index + 1
    );
    Thrown::new("TypeError", message, 0)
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
        Some(self.list().to_php_string())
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
        if let Some(written) = self.write(&name, arguments) {
            return Some(written);
        }
        let list = self.list();
        Some(match name.as_str() {
            "count" => self.php_count()?.map(Value::Int),
            "has" | "offsetexists" => Ok(list.has(offset).into()),
            "get" | "offsetget" => match list.get(offset) {
                Ok(violation) => Ok(ViolationObject::value(Arc::clone(violation))),
                Err(error) => Err(error.to_thrown()),
            },
            "__tostring" => Ok(list.to_php_string().into()),
            "findbycodes" => {
                let codes = match arguments.first() {
                    Some(Value::Array(codes)) => codes.values().cloned().collect(),
                    given => given.cloned().into_iter().collect::<Vec<_>>(),
                };
                let codes = codes.iter().filter_map(Value::to_php_string);
                let codes: Vec<String> = codes
                    .map(|code| code.to_string_lossy().into_owned())
                    .collect();
                let codes: Vec<&str> = codes.iter().map(String::as_str).collect();
                Ok(Self::value(list.find_by_codes(&codes)))
            }
            _ => return None,
        })
    }

    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        self.call_method("offsetGet", std::slice::from_ref(offset))
    }

    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(self.list().has(ops::to_int(offset))))
    }

    fn offset_set(&self, offset: Option<&Value>, value: Value) -> Option<Result<(), Thrown>> {
        let arguments = [offset.cloned().unwrap_or(Value::Null), value];
        Some(self.write("offsetset", &arguments)?.map(|_| ()))
    }

    fn offset_unset(&self, offset: &Value) -> Option<Result<(), Thrown>> {
        let removed = self.write("offsetunset", std::slice::from_ref(offset))?;
        Some(removed.map(|_| ()))
    }

    fn php_count(&self) -> Option<Result<i64, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(i64::try_from(self.list().count()).unwrap_or(i64::MAX)))
    }

    fn traverse(
        &self,
    ) -> Option<Result<Vec<(Value, Value)>, php2rs_compatibility_tools::value::Thrown>> {
        Some(Ok(self
            .list()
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
