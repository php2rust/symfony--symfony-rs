//! Port of Symfony\Component\Form\EnumFormTypeGuesser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form EnumFormTypeGuesser.php

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::class_table;

use crate::exception::Error;
use crate::extension::core::types::enum_type;
use crate::form_type_guesser_interface::FormTypeGuesserInterface;
use crate::guess::{HIGH_CONFIDENCE, TypeGuess, ValueGuess};
use crate::php;

/// `EnumFormTypeGuesser`: guesses `EnumType` for a property typed with an
/// enum.
#[derive(Debug, Default)]
pub struct EnumFormTypeGuesser {
    /// `$cache`: the enum (`?Enum` when nullable) of each class's
    /// property, `None` for `false`.
    cache: Mutex<HashMap<(String, String), Option<String>>>,
}

impl EnumFormTypeGuesser {
    /// `new EnumFormTypeGuesser()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `getPropertyType($class, $property)`.
    fn get_property_type(&self, class: &str, property: &str) -> Option<String> {
        let key = (class.to_owned(), property.to_owned());
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache
            .entry(key)
            .or_insert_with(|| Self::reflect_property_type(class, property))
            .clone()
    }

    /// The reflection part of `getPropertyType()`.
    fn reflect_property_type(class: &str, property: &str) -> Option<String> {
        let mut reflector = class_table::get(class.trim_start_matches('\\'))?;
        // a child class does not list the private properties of its parent classes
        while reflector.info.get_property(property).is_none() {
            let parent = reflector.info.parents.first()?;
            reflector = class_table::get(parent)?;
        }
        let ty = reflector.info.get_property(property)?.ty.as_ref()?;
        let name = ty.name()?;
        if !php::enum_exists(name) {
            return None;
        }
        Some(if ty.allows_null() {
            format!("?{name}")
        } else {
            name.to_owned()
        })
    }
}

impl FormTypeGuesserInterface for EnumFormTypeGuesser {
    fn guess_type(&self, class: &str, property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        let Some(enum_) = self.get_property_type(class, property) else {
            return Ok(None);
        };
        let mut options = PhpArray::new();
        options.insert("class", Value::from(enum_.trim_start_matches('?')));
        Ok(Some(Arc::new(TypeGuess::new(
            enum_type::CLASS,
            options,
            HIGH_CONFIDENCE,
        )?)))
    }

    fn guess_required(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        let Some(enum_) = self.get_property_type(class, property) else {
            return Ok(None);
        };
        Ok(Some(Arc::new(ValueGuess::new(
            Value::from(!enum_.starts_with('?')),
            HIGH_CONFIDENCE,
        )?)))
    }

    fn guess_max_length(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(None)
    }

    fn guess_pattern(
        &self,
        _class: &str,
        _property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        Ok(None)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
