//! Port of Symfony\Component\Form\ChoiceList\ArrayChoiceList.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/ArrayChoiceList.php

use std::any::Any;
use std::collections::HashSet;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};

use crate::callable::Callable;
use crate::choice_list::choice_list_interface::ChoiceListInterface;
use crate::exception::Error;
use crate::php::{array_key, string_cast};

/// `ArrayChoiceList`: choices given as an array, grouped by nested arrays.
#[derive(Debug, Clone)]
pub struct ArrayChoiceList {
    /// `$choices`: the choices by their values.
    choices: PhpArray,
    /// `$structuredValues`: the values by the original keys.
    structured_values: PhpArray,
    /// `$originalKeys`: the original keys by the values.
    original_keys: PhpArray,
    /// `$valueCallback`.
    value_callback: Option<Callable>,
}

/// How values are made for the choices.
enum ValueSource<'a> {
    /// A callable: `(string) $value($choice)`.
    Callback(&'a Callable),
    /// `false === $choice ? '0' : (string) $choice`.
    Cast,
    /// Incrementing integers, from 0.
    Counter(i64),
}

impl ValueSource<'_> {
    fn next(&mut self, choice: &Value) -> Result<PhpString, Error> {
        match self {
            Self::Callback(callback) => string_cast(&callback.call(std::slice::from_ref(choice))?),
            Self::Cast => cast_choice(choice),
            Self::Counter(i) => {
                let value = PhpString::from(i.to_string());
                *i += 1;
                Ok(value)
            }
        }
    }
}

/// `false === $choice ? '0' : (string) $choice`.
fn cast_choice(choice: &Value) -> Result<PhpString, Error> {
    if matches!(choice, Value::Bool(false)) {
        Ok(PhpString::from("0"))
    } else {
        string_cast(choice)
    }
}

impl ArrayChoiceList {
    /// `new ArrayChoiceList($choices, $value)`: without a value callable,
    /// the choices' string forms are the values when they are scalars
    /// with no duplicate string forms, and incrementing integers
    /// otherwise.
    ///
    /// # Errors
    ///
    /// What the value callable throws.
    pub fn new(choices: &PhpArray, value: Option<Callable>) -> Result<Self, Error> {
        let castable = value.is_none() && castable_to_string(choices, &mut HashSet::new());
        let mut source = match &value {
            Some(callback) => ValueSource::Callback(callback),
            None if castable => ValueSource::Cast,
            None => ValueSource::Counter(0),
        };
        let mut list = Flattened::default();
        flatten(choices, &mut source, &mut list, None)?;
        // A cast to a string is deterministic, so it is kept as the value
        // callback.
        let value_callback = match value {
            Some(callback) => Some(callback),
            None if castable => Some(Callable::new(|arguments| {
                cast_choice(arguments.first().unwrap_or(&Value::Null)).map(Value::String)
            })),
            None => None,
        };
        Ok(Self {
            choices: list.choices,
            structured_values: list.structured_values,
            original_keys: list.original_keys,
            value_callback,
        })
    }
}

/// The output variables of `flatten()`.
#[derive(Default)]
struct Flattened {
    choices: PhpArray,
    original_keys: PhpArray,
    structured_values: PhpArray,
}

/// `flatten()`: groups (nested arrays) are flattened; their values stay
/// nested in the structured values. `group` is the structured values of
/// the group being flattened: `None` until its first choice, as PHP's
/// reference to an unset element is `null`.
fn flatten(
    choices: &PhpArray,
    value: &mut ValueSource<'_>,
    out: &mut Flattened,
    mut group: Option<&mut Option<PhpArray>>,
) -> Result<(), Error> {
    for (key, choice) in choices.iter() {
        if let Value::Array(nested) = choice {
            let mut structured = None;
            flatten(nested, value, out, Some(&mut structured))?;
            let structured = structured.map_or(Value::Null, Value::from);
            match group.as_deref_mut() {
                Some(group) => {
                    group
                        .get_or_insert_with(PhpArray::new)
                        .insert(key.clone(), structured);
                }
                None => out.structured_values.insert(key.clone(), structured),
            }
            continue;
        }

        let choice_value = value.next(choice)?;
        let value_key = Key::from_bytes(choice_value.as_bytes());
        out.choices.insert(value_key.clone(), choice.clone());
        out.original_keys.insert(value_key, key.to_value());
        match group.as_deref_mut() {
            Some(group) => {
                group
                    .get_or_insert_with(PhpArray::new)
                    .insert(key.clone(), Value::String(choice_value));
            }
            None => out
                .structured_values
                .insert(key.clone(), Value::String(choice_value)),
        }
    }
    Ok(())
}

/// `castableToString()`: whether all choices are scalars with distinct
/// string forms (`false` as `'0'`).
fn castable_to_string(choices: &PhpArray, cache: &mut HashSet<Vec<u8>>) -> bool {
    for choice in choices.values() {
        let string = match choice {
            Value::Array(nested) => {
                if !castable_to_string(nested, cache) {
                    return false;
                }
                continue;
            }
            Value::Bool(false) => b"0".to_vec(),
            Value::Bool(true) => b"1".to_vec(),
            Value::Int(_) | Value::Float(_) | Value::String(_) => choice
                .to_php_string()
                .unwrap_or_default()
                .as_bytes()
                .to_vec(),
            _ => return false,
        };
        // `isset($cache[$choice])` converts the string to a key.
        let key = Key::from_bytes(&string).bytes().into_owned();
        if !cache.insert(key) {
            return false;
        }
    }
    true
}

impl ChoiceListInterface for ArrayChoiceList {
    fn get_choices(&self) -> Result<PhpArray, Error> {
        Ok(self.choices.clone())
    }

    fn get_values(&self) -> Result<PhpArray, Error> {
        Ok(PhpArray::list(self.choices.keys().map(|key| {
            Value::String(PhpString::from(key.bytes().into_owned()))
        })))
    }

    fn get_structured_values(&self) -> Result<PhpArray, Error> {
        Ok(self.structured_values.clone())
    }

    fn get_original_keys(&self) -> Result<PhpArray, Error> {
        Ok(self.original_keys.clone())
    }

    fn get_choices_for_values(&self, values: &PhpArray) -> Result<PhpArray, Error> {
        let mut choices = PhpArray::new();
        for (i, given_value) in values.iter() {
            let key = array_key(given_value)?;
            if let Some(choice) = self.choices.get(&key) {
                choices.insert(i.clone(), choice.clone());
            }
        }
        Ok(choices)
    }

    fn get_values_for_choices(&self, choices: &PhpArray) -> Result<PhpArray, Error> {
        let mut values = PhpArray::new();

        // Use the value callback to compare choices by their values, if present
        if let Some(callback) = &self.value_callback {
            for (i, given_choice) in choices.iter() {
                let given_value = string_cast(&callback.call(std::slice::from_ref(given_choice))?)?;
                // array_intersect(): kept when its string form is one of the
                // values.
                if self
                    .choices
                    .keys()
                    .any(|k| *k.bytes() == *given_value.as_bytes())
                {
                    values.insert(i.clone(), Value::String(given_value));
                }
            }
            return Ok(values);
        }

        // Otherwise compare choices by identity
        for (i, given_choice) in choices.iter() {
            if let Some((value, _)) = self.choices.iter().find(|(_, c)| c.identical(given_choice)) {
                values.insert(
                    i.clone(),
                    Value::String(PhpString::from(value.bytes().into_owned())),
                );
            }
        }
        Ok(values)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
