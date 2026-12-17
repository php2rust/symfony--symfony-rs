//! How [`crate::deep_clone`] reads and writes the objects of PHP's own
//! classes that `php-value` and `php-date` implement: the date classes
//! (`__serialize()` / `__unserialize()` of their `date`, `timezone_type`
//! and `timezone`), `ArrayObject` and `ArrayIterator` (`[flags, storage,
//! members]`), `SplObjectStorage` (`[[object, info, ...], members]`) and
//! the exceptions and errors ([`crate::throwable`]), and `BcMath\Number`
//! (`['value' => <its string form>]`).
//!
//! The SPL objects are made empty first and filled by `__unserialize()`,
//! so they can hold themselves; the dates hold no object and are built in
//! one step.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php_date::object::DateTime;
use php_date::{DateTimeImmutable, DateTimeZone};
use php_value::bcmath::BcNumber;
use php_value::object::{ArrayIterator, ArrayObject};
use php_value::spl::SplObjectStorage;
use php_value::value::{Object, new_object};
use php_value::{Key, PhpArray, Value};

use crate::deep_clone::{Build, Describe, MutableClass, Restored, State};
use crate::throwable;
use crate::var_exporter::Error;

/// The hooks of `class` when it is one of PHP's own classes here.
pub(crate) fn hooks(class: &str) -> Option<Hooks> {
    let lower = class.to_ascii_lowercase();
    Some(match lower.as_str() {
        "datetime" | "datetimeimmutable" | "datetimezone" => {
            Hooks::Built(date_describe(), date_build(lower))
        }
        "arrayobject" => Hooks::Mutable(array_like(true)),
        "arrayiterator" => Hooks::Mutable(array_like(false)),
        "splobjectstorage" => Hooks::Mutable(object_storage()),
        "bcmath\\number" => Hooks::Built(number_describe(), number_build()),
        _ => Hooks::Mutable(throwable::class_hooks(class)?),
    })
}

pub(crate) enum Hooks {
    Built(Describe, Build),
    Mutable(MutableClass),
}

fn argument_error(class: &str) -> Error {
    Error(format!(
        "deepclone_from_array(): could not reconstruct \"{class}\" via __unserialize()"
    ))
}

fn string_at(data: &PhpArray, key: &str) -> Option<String> {
    match data.get(&Key::from(key)) {
        Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// `__serialize()` of a date, a date time zone: what `(array)` gives.
fn date_describe() -> Describe {
    Arc::new(|object: &Object| Some(State::Unserialize(object.properties())))
}

fn date_build(class: String) -> Build {
    Arc::new(move |restored: Restored| {
        let Restored::Unserialize(data) = restored else {
            return Err(argument_error(&class));
        };
        let zone = string_at(&data, "timezone")
            .and_then(|zone| DateTimeZone::new(&zone).ok())
            .ok_or_else(|| argument_error(&class))?;
        if class == "datetimezone" {
            return Ok(new_object(zone));
        }
        let instant = string_at(&data, "date")
            .and_then(|text| DateTimeImmutable::new(&text, Some(&zone)).ok())
            .ok_or_else(|| argument_error(&class))?;
        Ok(if class == "datetime" {
            new_object(DateTime::new(instant))
        } else {
            new_object(instant)
        })
    })
}

/// `BcMath\Number::__serialize()`: its string form under `value`.
fn number_describe() -> Describe {
    Arc::new(|object: &Object| {
        let number = object.downcast_ref::<BcNumber>()?;
        let mut data = PhpArray::new();
        data.insert("value", Value::String(number.to_php_string()));
        Some(State::Unserialize(data))
    })
}

fn number_build() -> Build {
    Arc::new(|restored: Restored| {
        let Restored::Unserialize(data) = restored else {
            return Err(argument_error(BcNumber::CLASS));
        };
        match data.get(&Key::from("value")) {
            Some(Value::String(text)) => BcNumber::parse(text.as_bytes()),
            _ => None,
        }
        .map(new_object)
        .ok_or_else(|| argument_error(BcNumber::CLASS))
    })
}

fn not_writable(object: &Object) -> Error {
    Error(format!(
        "Cannot create dynamic property {}::$",
        object.class()
    ))
}

/// The `__serialize()` array of an object, from its `__serialize` method.
fn magic(object: &Object) -> Option<PhpArray> {
    match object.call_method("__serialize", &[])? {
        Ok(Value::Array(data)) => Some(data),
        _ => None,
    }
}

/// `ArrayObject` (`is_object`) and `ArrayIterator`: `[flags, storage,
/// members, iterator class]`.
fn array_like(is_object: bool) -> MutableClass {
    static OBJECT: LazyLock<MutableClass> = LazyLock::new(|| array_like_hooks(true));
    static ITERATOR: LazyLock<MutableClass> = LazyLock::new(|| array_like_hooks(false));
    if is_object {
        OBJECT.clone()
    } else {
        ITERATOR.clone()
    }
}

fn array_like_hooks(is_object: bool) -> MutableClass {
    MutableClass {
        describe: Arc::new(|object: &Object| magic(object).map(State::Unserialize)),
        instantiate: Arc::new(move || {
            Ok(if is_object {
                new_object(ArrayObject::new(PhpArray::new()))
            } else {
                new_object(ArrayIterator::new(PhpArray::new()))
            })
        }),
        hydrate: Arc::new(|object: &Object, _: &str, _: &Key, _: Value| Err(not_writable(object))),
        wakeup: None,
        unserialize: Some(Arc::new(|object: &Object, data: PhpArray| {
            fill_array_like(object, &data)
        })),
    }
}

/// `__unserialize([flags, storage, ...])` of an empty `ArrayObject` or
/// `ArrayIterator`.
pub(crate) fn fill_array_like(object: &Object, data: &PhpArray) -> Result<(), Error> {
    let failed = |e: php_value::value::Thrown| Error(e.message.to_string_lossy().into_owned());
    if let Some(flags) = data.get(&Key::Int(0))
        && let Some(result) = object.call_method("setFlags", std::slice::from_ref(flags))
    {
        result.map_err(failed)?;
    }
    if let Some(Value::Array(storage)) = data.get(&Key::Int(1)) {
        for (key, value) in storage.iter() {
            if let Some(result) = object.offset_set(Some(&key.to_value()), value.clone()) {
                result.map_err(failed)?;
            }
        }
    }
    Ok(())
}

/// `SplObjectStorage`: `[[object, info, ...], members]`.
fn object_storage() -> MutableClass {
    static CLASS: LazyLock<MutableClass> = LazyLock::new(|| MutableClass {
        describe: Arc::new(|object: &Object| magic(object).map(State::Unserialize)),
        instantiate: Arc::new(|| Ok(new_object(SplObjectStorage::new()))),
        hydrate: Arc::new(|object: &Object, _: &str, _: &Key, _: Value| Err(not_writable(object))),
        wakeup: None,
        unserialize: Some(Arc::new(|object: &Object, data: PhpArray| {
            match data.get(&Key::Int(0)) {
                Some(Value::Array(pairs)) => fill_object_storage(object, pairs),
                _ => Ok(()),
            }
        })),
    });
    CLASS.clone()
}

/// Attaches each `object, info` pair of `pairs` to a `SplObjectStorage`.
pub(crate) fn fill_object_storage(object: &Object, pairs: &PhpArray) -> Result<(), Error> {
    let Some(storage) = object.downcast_ref::<SplObjectStorage>() else {
        return Err(not_writable(object));
    };
    let values: Vec<Value> = pairs.values().cloned().collect();
    for pair in values.chunks(2) {
        let [Value::Object(key), info @ ..] = pair else {
            return Err(Error(
                "deepclone_from_array(): could not reconstruct \"SplObjectStorage\" via __unserialize()"
                    .to_owned(),
            ));
        };
        storage.attach(key.clone(), info.first().cloned().unwrap_or_default());
    }
    Ok(())
}
