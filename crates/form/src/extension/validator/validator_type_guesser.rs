//! Port of Symfony\Component\Form\Extension\Validator\ValidatorTypeGuesser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/ValidatorTypeGuesser.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_options_resolver::php::is_numeric_value;
use symfony_validator::constraint::{Constraint, ConstraintRef};
use symfony_validator::constraints::Names;
use symfony_validator::constraints::file::File;
use symfony_validator::constraints::image::Image;
use symfony_validator::constraints::length::{CountUnit, Length};
use symfony_validator::constraints::range::Range;
use symfony_validator::constraints::regex::Regex;
use symfony_validator::constraints::type_constraint::Type;
use symfony_validator::mapping::MetadataInterface;
use symfony_validator::mapping::class_metadata::SharedClassMetadata;
use symfony_validator::mapping::factory::MetadataFactoryInterface;

use crate::exception::Error;
use crate::extension::core::types::{
    checkbox_type, collection_type, country_type, currency_type, file_type, language_type,
    locale_type, text_type,
};
use crate::form_type_guesser_interface::FormTypeGuesserInterface;
use crate::guess::{
    self, Guess, HIGH_CONFIDENCE, LOW_CONFIDENCE, MEDIUM_CONFIDENCE, TypeGuess, ValueGuess,
};

const CONSTRAINTS: &str = "Symfony\\Component\\Validator\\Constraints\\";
const CORE_TYPES: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\";

/// `ValidatorTypeGuesser`: guesses the type and options of a field from
/// the constraints of its property.
pub struct ValidatorTypeGuesser {
    metadata_factory: Arc<dyn MetadataFactoryInterface>,
}

impl fmt::Debug for ValidatorTypeGuesser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ValidatorTypeGuesser")
            .finish_non_exhaustive()
    }
}

/// The short name of a constraint of this component.
fn short_class(constraint: &dyn Constraint) -> Option<&str> {
    constraint.class().strip_prefix(CONSTRAINTS)
}

/// The single type of a `Type` constraint (`switch ($constraint->type)`
/// matches no array).
fn single_type(constraint: &Type) -> Option<&str> {
    match &constraint.r#type {
        Names::One(name) => Some(name),
        Names::Many(_) => None,
    }
}

fn type_guess(type_: &str, options: PhpArray, confidence: i64) -> Result<Option<TypeGuess>, Error> {
    TypeGuess::new(type_, options, confidence).map(Some)
}

fn core_type(short: &str) -> String {
    format!("{CORE_TYPES}{short}")
}

/// `['input' => $input]`.
fn input(input: &str) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("input", Value::from(input));
    options
}

/// `(string) $number` of an `is_numeric()` value.
fn number_string(value: &Value) -> String {
    crate::php::string_cast(value).map_or_default(|s| s.to_string_lossy().into_owned())
}

/// `\in_array($constraint->type, ['double', 'float', 'numeric', 'real'], true)`.
fn is_float_type(constraint: &Type) -> bool {
    single_type(constraint).is_some_and(|t| matches!(t, "double" | "float" | "numeric" | "real"))
}

impl ValidatorTypeGuesser {
    /// `new ValidatorTypeGuesser($metadataFactory)`.
    pub fn new(metadata_factory: Arc<dyn MetadataFactoryInterface>) -> Self {
        Self { metadata_factory }
    }

    /// `guessTypeForConstraint($constraint)`.
    ///
    /// # Errors
    ///
    /// None in practice: the confidences are valid.
    #[expect(clippy::unused_self, reason = "upstream's public method")]
    pub fn guess_type_for_constraint(
        &self,
        constraint: &dyn Constraint,
    ) -> Result<Option<TypeGuess>, Error> {
        let Some(short) = short_class(constraint) else {
            return Ok(None);
        };
        match short {
            "Type" => {
                let Some(constraint) = constraint.downcast_ref::<Type>() else {
                    return Ok(None);
                };
                match single_type(constraint) {
                    Some("array") => {
                        type_guess(collection_type::CLASS, PhpArray::new(), MEDIUM_CONFIDENCE)
                    }
                    Some("boolean" | "bool") => {
                        type_guess(checkbox_type::CLASS, PhpArray::new(), MEDIUM_CONFIDENCE)
                    }
                    Some("double" | "float" | "numeric" | "real") => {
                        type_guess(&core_type("NumberType"), PhpArray::new(), MEDIUM_CONFIDENCE)
                    }
                    Some("integer" | "int" | "long") => type_guess(
                        &core_type("IntegerType"),
                        PhpArray::new(),
                        MEDIUM_CONFIDENCE,
                    ),
                    Some("DateTime" | "\\DateTime") => {
                        type_guess(&core_type("DateType"), PhpArray::new(), MEDIUM_CONFIDENCE)
                    }
                    Some(
                        "DateTimeImmutable"
                        | "\\DateTimeImmutable"
                        | "DateTimeInterface"
                        | "\\DateTimeInterface",
                    ) => type_guess(
                        &core_type("DateType"),
                        input("datetime_immutable"),
                        MEDIUM_CONFIDENCE,
                    ),
                    Some("string") => type_guess(text_type::CLASS, PhpArray::new(), LOW_CONFIDENCE),
                    _ => Ok(None),
                }
            }
            "Country" => type_guess(country_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE),
            "Currency" => type_guess(currency_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE),
            "Date" => type_guess(&core_type("DateType"), input("string"), HIGH_CONFIDENCE),
            "DateTime" => type_guess(&core_type("DateTimeType"), input("string"), HIGH_CONFIDENCE),
            "Email" => type_guess(&core_type("EmailType"), PhpArray::new(), HIGH_CONFIDENCE),
            "File" | "Image" => {
                let mime_types = match constraint.downcast_ref::<File>() {
                    Some(file) => Some(&file.mime_types),
                    None => constraint
                        .downcast_ref::<Image>()
                        .map(|image| &image.file.mime_types),
                };
                let mut options = PhpArray::new();
                if let Some(mime_types) = mime_types.filter(|m| m.is_truthy()) {
                    let mime_types: Vec<String> = match mime_types {
                        Value::Array(array) => array
                            .values()
                            .map(|m| {
                                crate::php::string_cast(m).map(|m| m.to_string_lossy().into_owned())
                            })
                            .collect::<Result<_, _>>()?,
                        other => vec![
                            crate::php::string_cast(other)?
                                .to_string_lossy()
                                .into_owned(),
                        ],
                    };
                    let mut attr = PhpArray::new();
                    attr.insert("accept", Value::from(mime_types.join(",")));
                    options.insert("attr", Value::Array(attr));
                }
                type_guess(file_type::CLASS, options, HIGH_CONFIDENCE)
            }
            "Language" => type_guess(language_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE),
            "Locale" => type_guess(locale_type::CLASS, PhpArray::new(), HIGH_CONFIDENCE),
            "Time" => type_guess(&core_type("TimeType"), input("string"), HIGH_CONFIDENCE),
            "Url" => type_guess(&core_type("UrlType"), PhpArray::new(), HIGH_CONFIDENCE),
            "Ip" => type_guess(text_type::CLASS, PhpArray::new(), MEDIUM_CONFIDENCE),
            "Length" | "Regex" => type_guess(text_type::CLASS, PhpArray::new(), LOW_CONFIDENCE),
            "Range" => type_guess(&core_type("NumberType"), PhpArray::new(), LOW_CONFIDENCE),
            "Count" => type_guess(collection_type::CLASS, PhpArray::new(), LOW_CONFIDENCE),
            "IsTrue" | "IsFalse" => {
                type_guess(checkbox_type::CLASS, PhpArray::new(), MEDIUM_CONFIDENCE)
            }
            _ => Ok(None),
        }
    }

    /// `guessRequiredForConstraint($constraint)`.
    ///
    /// # Errors
    ///
    /// None in practice: the confidences are valid.
    #[expect(clippy::unused_self, reason = "upstream's public method")]
    pub fn guess_required_for_constraint(
        &self,
        constraint: &dyn Constraint,
    ) -> Result<Option<ValueGuess>, Error> {
        match short_class(constraint) {
            Some("NotNull" | "NotBlank" | "IsTrue") => {
                ValueGuess::new(Value::Bool(true), HIGH_CONFIDENCE).map(Some)
            }
            _ => Ok(None),
        }
    }

    /// `guessMaxLengthForConstraint($constraint)`.
    ///
    /// # Errors
    ///
    /// None in practice: the confidences are valid.
    #[expect(clippy::unused_self, reason = "upstream's public method")]
    pub fn guess_max_length_for_constraint(
        &self,
        constraint: &dyn Constraint,
    ) -> Result<Option<ValueGuess>, Error> {
        if let Some(length) = constraint.downcast_ref::<Length>() {
            if let Some(max) = length.max
                && length.count_unit != CountUnit::Graphemes
            {
                return ValueGuess::new(Value::Int(max), HIGH_CONFIDENCE).map(Some);
            }
        } else if let Some(type_) = constraint.downcast_ref::<Type>() {
            if is_float_type(type_) {
                return ValueGuess::new(Value::Null, MEDIUM_CONFIDENCE).map(Some);
            }
        } else if let Some(range) = constraint.downcast_ref::<Range>()
            && is_numeric_value(&range.max)
        {
            let length = i64::try_from(number_string(&range.max).len()).unwrap_or(i64::MAX);
            return ValueGuess::new(Value::Int(length), LOW_CONFIDENCE).map(Some);
        }
        Ok(None)
    }

    /// `guessPatternForConstraint($constraint)`.
    ///
    /// # Errors
    ///
    /// None in practice: the confidences are valid.
    #[expect(clippy::unused_self, reason = "upstream's public method")]
    pub fn guess_pattern_for_constraint(
        &self,
        constraint: &dyn Constraint,
    ) -> Result<Option<ValueGuess>, Error> {
        if let Some(length) = constraint.downcast_ref::<Length>() {
            if let Some(min) = length.min
                && length.count_unit != CountUnit::Bytes
                && length.charset.eq_ignore_ascii_case("UTF-8")
            {
                return ValueGuess::new(Value::from(format!(".{{{min},}}")), LOW_CONFIDENCE)
                    .map(Some);
            }
        } else if let Some(regex) = constraint.downcast_ref::<Regex>() {
            if let Some(html_pattern) = regex.get_html_pattern() {
                return ValueGuess::new(Value::from(html_pattern), HIGH_CONFIDENCE).map(Some);
            }
        } else if let Some(range) = constraint.downcast_ref::<Range>() {
            if is_numeric_value(&range.min) {
                let length = number_string(&range.min).len();
                return ValueGuess::new(Value::from(format!(".{{{length},}}")), LOW_CONFIDENCE)
                    .map(Some);
            }
        } else if let Some(type_) = constraint.downcast_ref::<Type>()
            && is_float_type(type_)
        {
            return ValueGuess::new(Value::Null, MEDIUM_CONFIDENCE).map(Some);
        }
        Ok(None)
    }

    /// The constraints of the property of the class.
    fn constraints(&self, class: &str, property: &str) -> Result<Vec<ConstraintRef>, Error> {
        let metadata = self
            .metadata_factory
            .get_metadata_for(&Value::from(class))
            .map_err(|e| Error::php(e.to_thrown()))?;
        let Some(class_metadata) = metadata.downcast_ref::<SharedClassMetadata>() else {
            return Ok(Vec::new());
        };
        let class_metadata = class_metadata.read();
        if !class_metadata.has_property_metadata(property) {
            return Ok(Vec::new());
        }
        Ok(class_metadata
            .get_property_metadata(property)
            .into_iter()
            .flat_map(MetadataInterface::get_constraints)
            .collect())
    }

    /// `guess($class, $property, $closure, $defaultValue)`.
    fn guess<G: Guess>(
        &self,
        class: &str,
        property: &str,
        closure: impl Fn(&Self, &dyn Constraint) -> Result<Option<G>, Error>,
        default: Option<G>,
    ) -> Result<Option<Arc<G>>, Error> {
        let mut guesses = Vec::new();
        for constraint in self.constraints(class, property)? {
            if let Some(guess) = closure(self, &*constraint)? {
                guesses.push(Arc::new(guess));
            }
        }
        if let Some(default) = default {
            guesses.push(Arc::new(default));
        }
        Ok(guess::get_best_guess(&guesses))
    }
}

impl FormTypeGuesserInterface for ValidatorTypeGuesser {
    fn guess_type(&self, class: &str, property: &str) -> Result<Option<Arc<TypeGuess>>, Error> {
        self.guess(class, property, Self::guess_type_for_constraint, None)
    }

    fn guess_required(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        // Without a constraint telling otherwise, a field is not required
        // (with LOW_CONFIDENCE).
        self.guess(
            class,
            property,
            Self::guess_required_for_constraint,
            Some(ValueGuess::new(Value::Bool(false), LOW_CONFIDENCE)?),
        )
    }

    fn guess_max_length(
        &self,
        class: &str,
        property: &str,
    ) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.guess(class, property, Self::guess_max_length_for_constraint, None)
    }

    fn guess_pattern(&self, class: &str, property: &str) -> Result<Option<Arc<ValueGuess>>, Error> {
        self.guess(class, property, Self::guess_pattern_for_constraint, None)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
