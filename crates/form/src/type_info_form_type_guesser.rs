//! Port of Symfony\Component\Form\TypeInfoFormTypeGuesser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form TypeInfoFormTypeGuesser.php

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_type_info::reflection::Subject;
use symfony_type_info::type_resolver::{TypeResolver, TypeResolverInterface};
use symfony_type_info::{Type, TypeIdentifier};
use symfony_validator::mapping::factory::MetadataCache;

use crate::class_reflection::ReflectionClass;
use crate::exception::Error;
use crate::extension::core::types::{
    checkbox_type, date_interval_type, date_time_type, integer_type, number_type,
};
use crate::form_type_guesser_interface::FormTypeGuesserInterface;
use crate::guess::{LOW_CONFIDENCE, MEDIUM_CONFIDENCE, TypeGuess, ValueGuess};

/// `array{?class-string, array<string, string>, ?bool}`: the guessed form
/// type, its options and the guessed value of the `required` option.
#[derive(Debug, Clone, Default, PartialEq)]
struct Guesses {
    type_: Option<&'static str>,
    input: Option<&'static str>,
    required: Option<bool>,
}

/// The form types and `input` options that are guessed.
const TYPES: [&str; 5] = [
    integer_type::CLASS,
    number_type::CLASS,
    checkbox_type::CLASS,
    date_time_type::CLASS,
    date_interval_type::CLASS,
];
const INPUTS: [&str; 3] = ["datetime", "datetime_immutable", "date_point"];

impl Guesses {
    fn new(type_: &'static str, required: Option<bool>) -> Self {
        Self {
            type_: Some(type_),
            input: None,
            required,
        }
    }

    fn date_time(input: &'static str, required: Option<bool>) -> Self {
        Self {
            type_: Some(date_time_type::CLASS),
            input: Some(input),
            required,
        }
    }

    fn options(&self) -> PhpArray {
        let mut options = PhpArray::new();
        if let Some(input) = self.input {
            options.insert("input", Value::from(input));
        }
        options
    }

    /// The array the cache keeps.
    fn to_value(&self) -> Value {
        Value::Array(PhpArray::list([
            self.type_.map_or(Value::Null, Value::from),
            Value::Array(self.options()),
            self.required.map_or(Value::Null, Value::from),
        ]))
    }

    /// The guesses of a cached array; what is not one of the guessed types
    /// is no guess.
    fn from_value(value: &Value) -> Self {
        fn known(names: &[&'static str], value: Option<&Value>) -> Option<&'static str> {
            let Some(Value::String(string)) = value else {
                return None;
            };
            names
                .iter()
                .copied()
                .find(|name| name.as_bytes() == string.as_bytes())
        }
        let Value::Array(guesses) = value else {
            return Self::default();
        };
        Self {
            type_: known(&TYPES, guesses.get(&Key::Int(0))),
            input: match guesses.get(&Key::Int(1)) {
                Some(Value::Array(options)) => known(&INPUTS, options.get(&Key::from("input"))),
                _ => None,
            },
            required: match guesses.get(&Key::Int(2)) {
                Some(Value::Bool(required)) => Some(*required),
                _ => None,
            },
        }
    }
}

/// `TypeInfoFormTypeGuesser`: guesses the form type of a field from the
/// declared type of the property it is named after.
pub struct TypeInfoFormTypeGuesser {
    type_resolver: Arc<dyn TypeResolverInterface>,
    cache: Option<Arc<dyn MetadataCache>>,
    guesses: Mutex<HashMap<(String, String), Guesses>>,
}

impl std::fmt::Debug for TypeInfoFormTypeGuesser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TypeInfoFormTypeGuesser")
            .finish_non_exhaustive()
    }
}

impl TypeInfoFormTypeGuesser {
    /// `TypeInfoFormTypeGuesser::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\TypeInfoFormTypeGuesser";

    /// `new TypeInfoFormTypeGuesser($typeResolver, $cache)`. Any psr-cache
    /// pool is a cache.
    pub fn new(
        type_resolver: Option<Arc<dyn TypeResolverInterface>>,
        cache: Option<Arc<dyn MetadataCache>>,
    ) -> Self {
        Self {
            type_resolver: type_resolver.unwrap_or_else(|| Arc::new(TypeResolver::create(None))),
            cache,
            guesses: Mutex::default(),
        }
    }

    /// `getGuesses($class, $property)`.
    fn get_guesses(&self, class: &str, property: &str) -> Result<Guesses, Error> {
        let memo = (class.to_owned(), property.to_owned());
        let known = self
            .guesses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&memo)
            .cloned();
        if let Some(guesses) = known {
            return Ok(guesses);
        }

        let guesses = match &self.cache {
            None => self.compute_guesses(class, property),
            Some(cache) => {
                // rawurlencode() escapes the characters that PSR-6 keys do not allow
                let key = rawurlencode(format!("{class}::{property}").as_bytes());
                let error = |e: symfony_validator::exception::Error| Error::php(e.to_thrown());
                if let Some(cached) = cache.fetch(&key).map_err(error)? {
                    Guesses::from_value(&cached)
                } else {
                    let guesses = self.compute_guesses(class, property);
                    cache.store(&key, guesses.to_value()).map_err(error)?;
                    guesses
                }
            }
        };

        self.guesses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(memo, guesses.clone());
        Ok(guesses)
    }

    /// `computeGuesses($class, $property)`.
    fn compute_guesses(&self, class: &str, property: &str) -> Guesses {
        // a child class does not list the private properties of its parent classes
        let Some((_, property)) =
            ReflectionClass::new(class).and_then(|c| c.property_or_inherited(property))
        else {
            return Guesses::default();
        };
        let Ok(ty) = self
            .type_resolver
            .resolve(&Subject::Property(&property), None)
        else {
            return Guesses::default();
        };

        if ty.is_identified_by(&[TypeIdentifier::Mixed.into()]) {
            return Guesses::default();
        }

        let builtin = |ty: &Type| match ty {
            Type::Builtin(ty) => Some(ty.get_type_identifier()),
            _ => None,
        };

        // a required checkbox must be checked, while a bool property accepts false too
        let required =
            (ty.is_nullable() || builtin(&ty) == Some(TypeIdentifier::Bool)).then_some(false);
        let nothing = Guesses {
            required,
            ..Guesses::default()
        };

        let ty = match &ty {
            Type::Nullable(ty) => ty.get_wrapped_type(),
            ty => ty,
        };

        if let Some(identifier) = builtin(ty) {
            return match identifier {
                TypeIdentifier::Int => Guesses::new(integer_type::CLASS, required),
                TypeIdentifier::Float => Guesses::new(number_type::CLASS, required),
                TypeIdentifier::Bool => Guesses::new(checkbox_type::CLASS, required),
                _ => nothing,
            };
        }

        if !ty.is_object_type() {
            return nothing;
        }

        // the form types create instances of these exact classes, which a property typed with a subclass would reject
        match ty.get_class_name() {
            Some("DateTime") => Guesses::date_time("datetime", required),
            Some("DateTimeImmutable" | "DateTimeInterface") => {
                Guesses::date_time("datetime_immutable", required)
            }
            Some("Symfony\\Component\\Clock\\DatePoint") => {
                Guesses::date_time("date_point", required)
            }
            Some("DateInterval") => Guesses::new(date_interval_type::CLASS, required),
            _ => nothing,
        }
    }
}

impl FormTypeGuesserInterface for TypeInfoFormTypeGuesser {
    fn guess_type(&self, class: &str, property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        let guesses = self.get_guesses(class, property)?;
        guesses
            .type_
            .map(|type_| TypeGuess::new(type_, guesses.options(), MEDIUM_CONFIDENCE).map(Arc::new))
            .transpose()
    }

    fn guess_required(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.get_guesses(class, property)?
            .required
            .map(|required| ValueGuess::new(Value::from(required), LOW_CONFIDENCE).map(Arc::new))
            .transpose()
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
