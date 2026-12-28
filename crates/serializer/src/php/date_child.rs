//! An object of an application's subclass of `\DateTime` or
//! `\DateTimeImmutable` (`class DateTimeChild extends \DateTime {}`):
//! the date object of php-date under the subclass's name.
//!
//! Upstream: none

use std::cmp::Ordering;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use symfony_type_info::class_table;

/// A date object whose class is a subclass of a date class.
#[derive(Debug)]
pub struct DateChild {
    class: String,
    inner: Object,
}

impl DateChild {
    /// `new $class(...)` for a subclass of `\DateTimeImmutable`
    /// (`mutable` false) or of `\DateTime` (`mutable` true).
    pub fn value(class: &str, date: DateTimeImmutable, mutable: bool) -> Value {
        let inner = if mutable {
            DateTime::object(date)
        } else {
            Value::new_object(date)
        };
        let Some(inner) = inner.as_object().cloned() else {
            return inner;
        };
        Value::new_object(Self {
            class: class.trim_start_matches('\\').to_owned(),
            inner,
        })
    }

    /// The date of a date value: a date object of php-date, or one of a
    /// subclass.
    pub fn date_of(value: &Value) -> Option<DateTimeImmutable> {
        php2rs_compatibility_tools::date::object::date_of(value).or_else(|| {
            let child = value.as_object()?.downcast_ref::<Self>()?;
            php2rs_compatibility_tools::date::object::date_of(&Value::Object(child.inner.clone()))
        })
    }
}

impl PhpObject for DateChild {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        self.inner.properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.class.eq_ignore_ascii_case(class)
            || class_table::is_a(&self.class, class)
            || self.inner.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.inner.methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.inner.call_method(name, arguments)
    }

    fn compare_to(&self, other: &dyn PhpObject) -> Option<Ordering> {
        let other = other
            .downcast_ref::<Self>()
            .map_or_else(|| other, |child| &*child.inner);
        self.inner.compare_to(other)
    }
}
