//! Port of Symfony\Component\Workflow\MarkingStore\MethodMarkingStore.php.
//!
//! The marking is read with the subject's public `get<Property>()` method
//! or its public property, and written with `set<Property>($marking,
//! $context)` or the property, as PHP code outside the class would
//! (`php2rs_compatibility_tools::value::reflection::engine`: visibility, typed properties, return
//! types). A setter parameter or property typed with a backed enum gets
//! `Enum::from($marking)`; the enums are the ones registered in the
//! [`Registry`] given to [`MethodMarkingStore::with_enums`].
//!
//! PHP caches the getter and setter kind per class; this port looks them
//! up on each call, which gives the same answers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow MarkingStore/MethodMarkingStore.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::object::{EnumCase, backed_enum_from};
use php2rs_compatibility_tools::value::reflection::class::Visibility;
use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::reflection::types::Type;
use php2rs_compatibility_tools::value::value::debug_class_name;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};

use crate::exception::{Error, Result};
use crate::marking::Marking;
use crate::marking_store::marking_store_interface::MarkingStoreInterface;

/// `MarkingStoreMethod`: how the subject holds its marking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    Method,
    Property,
}

#[derive(Debug, Clone)]
pub struct MethodMarkingStore {
    single_state: bool,
    property: String,
    enums: Option<Arc<Registry>>,
}

impl Default for MethodMarkingStore {
    fn default() -> Self {
        Self::new(false, "marking")
    }
}

impl MethodMarkingStore {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Workflow\\MarkingStore\\MethodMarkingStore";

    /// `new MethodMarkingStore($singleState, $property)`.
    pub fn new(single_state: bool, property: impl Into<String>) -> Self {
        Self {
            single_state,
            property: property.into(),
            enums: None,
        }
    }

    /// The backed enums a setter or property type may name.
    #[must_use]
    pub fn with_enums(mut self, enums: Arc<Registry>) -> Self {
        self.enums = Some(enums);
        self
    }

    pub fn is_single_state(&self) -> bool {
        self.single_state
    }

    pub fn property(&self) -> &str {
        &self.property
    }

    fn accessor(&self, prefix: &str) -> String {
        let mut chars = self.property.chars();
        let first = chars.next().map(|c| c.to_ascii_uppercase());
        format!(
            "{prefix}{}{}",
            first.map_or_else(String::new, String::from),
            chars.as_str()
        )
    }

    /// `getType()`: the kind, and the backed enum class a setter (or the
    /// property) is typed with.
    fn get_type(&self, subject: &Object, method: &str) -> Result<(Method, Option<String>)> {
        let ty = if let Some(class) = subject.class_info() {
            if let Some(info) = class
                .get_method(method)
                .filter(|m| m.visibility == Visibility::Public)
            {
                let ty = if info.number_of_required_parameters() > 0 {
                    info.parameters.first().and_then(|p| p.ty.clone())
                } else {
                    None
                };
                return Ok((Method::Method, self.backed_enum(ty.as_ref())));
            }
            match class.get_property(&self.property) {
                Some(property) if property.visibility == Visibility::Public => {
                    return Ok((Method::Property, self.backed_enum(property.ty.as_ref())));
                }
                Some(_) => None,
                None => {
                    // A dynamic property is public.
                    subject
                        .property_store()
                        .filter(|s| s.contains(&self.property))
                        .map(|_| (Method::Property, None))
                }
            }
        } else if subject
            .methods()
            .iter()
            .any(|m| m.eq_ignore_ascii_case(method))
        {
            Some((Method::Method, None))
        } else if subject.property(self.property.as_bytes()).is_some() {
            Some((Method::Property, None))
        } else {
            None
        };
        ty.ok_or_else(|| {
            Error::logic(format!(
                "Cannot store marking: class \"{}\" should have either a public method named \"{method}()\" or a public property named \"${}\"; none found.",
                debug_class_name(subject.class()),
                self.property
            ))
        })
    }

    /// The class of a `ReflectionNamedType` that is a backed enum.
    fn backed_enum(&self, ty: Option<&Type>) -> Option<String> {
        let name = match ty? {
            Type::Named(name) => name,
            Type::Union(types) => {
                let mut named = types
                    .iter()
                    .filter(|t| !matches!(t, Type::Named(n) if n == "null"));
                match (named.next(), named.next(), types.len()) {
                    (Some(Type::Named(name)), None, 2) => name,
                    _ => return None,
                }
            }
            Type::Intersection(_) => return None,
        };
        let cases = self.enums.as_ref()?.cases(name)?;
        cases
            .iter()
            .any(|c| {
                c.downcast_ref::<EnumCase>()
                    .and_then(EnumCase::value)
                    .is_some()
            })
            .then(|| name.clone())
    }
}

/// A PHP value as a place name (`(string) $marking`).
fn place_name(value: &Value) -> Result<String> {
    let string = match value {
        Value::Object(object) => {
            match object.downcast_ref::<EnumCase>().and_then(EnumCase::value) {
                // `$marking instanceof \BackedEnum`: its value.
                Some(value) => value.to_php_string(),
                None => object.to_php_string(),
            }
        }
        other => other.to_php_string(),
    };
    string
        .map(|s| s.to_string_lossy().into_owned())
        .ok_or_else(|| {
            Error::thrown(Thrown::new(
                "Error",
                format!(
                    "Object of class {} could not be converted to string",
                    value.debug_type()
                ),
                0,
            ))
        })
}

/// `$nbToken` of `Marking::mark(string $place, int $nbToken)`, coerced.
fn token_count(value: &Value) -> Result<i64> {
    match value {
        Value::Int(count) => Ok(*count),
        Value::Bool(b) => Ok(i64::from(*b)),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a float with no fractional part within i64 range is an int, as PHP coerces it"
        )]
        Value::Float(f) if f.fract() == 0.0 && f.abs() < 9.2e18 => Ok(*f as i64),
        Value::String(s) => match s.to_string_lossy().trim().parse::<i64>() {
            Ok(count) => Ok(count),
            Err(_) => Err(mark_type_error(value)),
        },
        other => Err(mark_type_error(other)),
    }
}

fn mark_type_error(value: &Value) -> Error {
    Error::thrown(Thrown::new(
        "TypeError",
        format!(
            "Symfony\\Component\\Workflow\\Marking::mark(): Argument #2 ($nbToken) must be of type int, {} given",
            value.value_name()
        ),
        0,
    ))
}

impl MarkingStoreInterface for MethodMarkingStore {
    fn get_marking(&self, subject: &Object) -> Result<Marking> {
        let method = self.accessor("get");
        let read = match self.get_type(subject, &method)?.0 {
            Method::Method => engine::call(subject, &method, &[]),
            Method::Property => engine::read_property(subject, &self.property),
        };
        let marking = match read {
            Ok(value) => value,
            Err(thrown) => {
                let message = thrown.message.to_string_lossy();
                let suffix = format!(
                    "::${} must not be accessed before initialization",
                    self.property
                );
                // `catch (\Error $e)`: only an uninitialized typed property
                // of this name reads as no marking.
                let is_error = matches!(
                    thrown.class.as_str(),
                    "Error" | "TypeError" | "ArgumentCountError" | "ValueError"
                );
                if !is_error
                    || !message.starts_with("Typed property ")
                    || !message.ends_with(&suffix)
                {
                    return Err(Error::thrown(thrown));
                }
                Value::Null
            }
        };
        if matches!(marking, Value::Null) {
            return Ok(Marking::new());
        }
        if self.single_state {
            let mut result = Marking::new();
            result.mark(&place_name(&marking)?);
            return Ok(result);
        }
        let Value::Array(places) = marking else {
            return Err(Error::logic(format!(
                "The marking stored in \"{}::${}\" is not an array and the Workflow's Marking store is instantiated with $singleState=false.",
                debug_class_name(subject.class()),
                self.property
            )));
        };
        let mut result = Marking::new();
        for (place, tokens) in places.iter() {
            result.mark_tokens(&key_name(place), token_count(tokens)?)?;
        }
        Ok(result)
    }

    fn set_marking(&self, subject: &Object, marking: &Marking, context: &PhpArray) -> Result<()> {
        let places = marking.get_places();
        let mut value = if self.single_state {
            // `key($marking)`: the first key, or null.
            match places.iter().next() {
                Some((Key::Int(i), _)) => Value::Int(*i),
                Some((Key::Str(s), _)) => Value::String(s.clone()),
                None => Value::Null,
            }
        } else {
            Value::Array(places)
        };
        let method = self.accessor("set");
        let (kind, ty) = self.get_type(subject, &method)?;
        if let Some(class) = ty {
            let cases = self
                .enums
                .as_ref()
                .and_then(|enums| enums.cases(&class))
                .unwrap_or_default();
            value = match backed_enum_from(&class, cases, &value) {
                Some(Ok(case)) => Value::Object(case),
                Some(Err(error)) => {
                    return Err(Error::thrown(Thrown::new(
                        error.class(),
                        error.message(),
                        0,
                    )));
                }
                None => value,
            };
        }
        match kind {
            Method::Method => {
                engine::call(subject, &method, &[value, Value::Array(context.clone())])?;
            }
            Method::Property => engine::write_property(subject, &self.property, value)?,
        }
        Ok(())
    }
}

/// An array key as a place name (`(string) $key`).
fn key_name(key: &Key) -> String {
    match key.to_value().to_php_string() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => String::new(),
    }
}
