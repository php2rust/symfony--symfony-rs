//! Port of Symfony\Component\Form\Util\EmptyDataGuesser.php: derives
//! `empty_data` from the type of the property a field is mapped to, when
//! it refuses null.
//!
//! Since `empty_data` is view data, the guess is expressed in view space
//! and is restricted to types that map a scalar to a single control.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Util/EmptyDataGuesser.php

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::reflection::Visibility;
use symfony_property_info::extractor::reflection_extractor::{
    ALLOW_MAGIC_GET, ALLOW_MAGIC_SET, ALLOW_PUBLIC, ReflectionExtractor,
};
use symfony_property_info::{Context, WriteType};

use crate::class_reflection::{ReflectionClass, named_type};

/// `EmptyDataGuesser`.
pub(crate) struct EmptyDataGuesser {
    write_info_extractor: ReflectionExtractor,
    /// The guesses by class and property.
    guesses: Mutex<HashMap<(String, String), Value>>,
}

impl Default for EmptyDataGuesser {
    fn default() -> Self {
        Self {
            // the same extractor as PropertyAccessor, so that the guess follows what it will write to
            write_info_extractor: ReflectionExtractor::new(
                Some(vec!["set".to_owned()]),
                None,
                None,
                false,
                ALLOW_PUBLIC,
                None,
                ALLOW_MAGIC_GET | ALLOW_MAGIC_SET,
            ),
            guesses: Mutex::default(),
        }
    }
}

impl EmptyDataGuesser {
    /// `guess($class, $property)`: the value to use as `empty_data`, or
    /// null when nothing can be guessed.
    pub(crate) fn guess(&self, class: &str, property: &str) -> Value {
        // the guess does not depend on the form type, so a class and a property are enough to identify it
        let key = (class.to_owned(), property.to_owned());
        let known = self
            .guesses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(guess) = known {
            return guess;
        }

        let guess = match self.write_target_type(class, property) {
            Some((name, false)) => match name.as_str() {
                "string" => Value::from(""),
                "int" | "float" => Value::from("0"),
                "bool" => Value::Bool(false),
                _ => Value::Null,
            },
            _ => Value::Null,
        };
        self.guesses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, guess.clone());
        guess
    }

    /// `getWriteTargetType($class, $property)`: the type of the target
    /// that the mapped value is written to, when PHP reflects it as a
    /// named type (its name and whether it allows null).
    ///
    /// Only a publicly writable mutator method or property is a write
    /// target, or the constructor argument of a promoted readonly
    /// property. The type of an accessor or of another constructor
    /// argument says nothing about what the value is written through.
    fn write_target_type(&self, class: &str, property: &str) -> Option<(String, bool)> {
        let class = ReflectionClass::new(class)?;
        let write_info = self
            .write_info_extractor
            .write_info(
                &class.info,
                property,
                &Context {
                    enable_getter_setter_extraction: Some(true),
                    enable_constructor_extraction: Some(false),
                    enable_adder_remover_extraction: Some(false),
                    ..Context::default()
                },
            )
            .ok()?;

        // the visibility is carried by the write info only, the target does not tell whether it can be written to
        let public = write_info
            .get_visibility()
            .is_ok_and(|visibility| visibility == Visibility::Public);
        let name = write_info.get_name().unwrap_or_default();

        match write_info.get_type() {
            WriteType::Method => {
                // ReflectionMethod of a method that does not exist (a magic one) throws
                let method = class.info.get_method(name)?;
                if public && let Some(parameter) = method.parameters.first() {
                    return named_type(parameter.ty.as_ref());
                }
            }
            WriteType::Property => {
                let target = class.info.get_property(name)?;
                if public {
                    let hook = class.set_hook(target);
                    let parameter = hook.as_ref().and_then(|hook| hook.parameters.first());
                    return named_type(
                        parameter.map_or(target.ty.as_ref(), |parameter| parameter.ty.as_ref()),
                    );
                }
            }
            _ => {}
        }
        promoted_readonly_property_type(&class, property)
    }
}

/// `getPromotedReadonlyPropertyType($class, $property)`: the type of a
/// promoted readonly property, which the form writes to through the
/// constructor.
fn promoted_readonly_property_type(
    class: &ReflectionClass,
    property: &str,
) -> Option<(String, bool)> {
    // a child class does not list the private properties of its parent classes
    let (class, property) = class.property_or_inherited(property)?;
    if class.is_promoted(&property) && property.is_readonly() {
        named_type(property.ty.as_ref())
    } else {
        None
    }
}
