//! Port of Symfony\Component\Validator\Constraints: the built-in
//! constraints and their validators. Each module ports a constraint and
//! its validator.
//!
//! Upstream: none

pub mod abstract_comparison;
pub mod all;
pub mod arguments;
pub mod at_least_one_of;
pub mod audio;
pub mod auto_mapping;
mod bc_math_number;
pub mod bic;
pub mod blank;
pub mod callback;
pub mod card_scheme;
pub mod cascade;
pub mod charset;
pub mod choice;
pub mod cidr;
pub mod collection;
pub mod comparable_values;
pub mod comparisons;
pub mod composite;
pub mod compound;
pub mod count;
pub mod country;
pub mod cron;
pub mod css_color;
pub mod currency;
pub mod date;
pub mod date_time;
pub mod divisible_by;
pub mod email;
pub mod existence;
pub mod expression;
pub mod expression_syntax;
pub mod factories;
pub mod file;
pub mod group_sequence;
pub mod group_sequence_provider;
pub mod hostname;
pub mod iban;
pub mod image;
pub mod intl_code;
pub mod ip;
pub mod is_false;
pub mod is_null;
pub mod is_true;
pub mod isbn;
pub mod isin;
pub mod issn;
pub mod json;
pub mod language;
pub mod length;
pub mod locale;
pub mod luhn;
pub mod mac_address;
pub mod no_suspicious_characters;
pub mod not_blank;
pub mod not_compromised_password;
pub mod not_null;
pub mod object_constraint;
pub mod object_constraint_validator;
pub mod password_strength;
pub mod range;
pub mod regex;
pub mod sequentially;
pub mod time;
pub mod timezone;
pub mod traverse;
pub mod type_constraint;
pub mod ulid;
pub mod unique;
pub mod url;
pub mod uuid;
pub mod valid;
pub mod video;
pub mod week;
pub mod when;
pub mod word_count;
pub mod xml;
pub mod yaml;

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_property_access::exception::Class as AccessClass;
use symfony_property_access::{PropertyAccess, PropertyAccessorInterface};

use crate::constraint::Constraint;
use crate::constraint_validator_factory::ConstraintValidatorRef;
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The namespace of the built-in constraints.
pub const NAMESPACE: &str = "Symfony\\Component\\Validator\\Constraints\\";

/// How to create a validator of a registered class.
type CreateValidator = std::sync::Arc<dyn Fn() -> Option<ConstraintValidatorRef> + Send + Sync>;

/// The validator classes other crates register ([`register_validator`]):
/// the class name (lower case) and how to create one.
static REGISTERED_VALIDATORS: std::sync::LazyLock<
    std::sync::RwLock<std::collections::HashMap<String, CreateValidator>>,
> = std::sync::LazyLock::new(Default::default);

/// Makes `new $class()` of a validator class outside this crate (such as
/// symfony/form's `FormValidator`) create the validator `create` returns;
/// with `None`, the class does not exist.
///
/// The validators of an application that are PHP values are made with
/// [`object_constraint_validator::ObjectConstraintValidator::of`].
pub fn register_validator(
    class: &str,
    create: impl Fn() -> Option<ConstraintValidatorRef> + Send + Sync + 'static,
) {
    REGISTERED_VALIDATORS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(
            class.trim_start_matches('\\').to_ascii_lowercase(),
            std::sync::Arc::new(create),
        );
}

/// `new $class()` for the validator class `class` of a built-in
/// constraint, or of a class registered with [`register_validator`].
pub fn new_validator(class: &str) -> Option<ConstraintValidatorRef> {
    let registered = REGISTERED_VALIDATORS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&class.trim_start_matches('\\').to_ascii_lowercase())
        .cloned();
    if let Some(create) = registered {
        return create();
    }
    let short = class.trim_start_matches('\\').strip_prefix(NAMESPACE)?;
    let validator: ConstraintValidatorRef = match short {
        "AllValidator" => Arc::new(all::AllValidator),
        "AtLeastOneOfValidator" => Arc::new(at_least_one_of::AtLeastOneOfValidator),
        "BicValidator" => Arc::new(bic::BicValidator),
        "BlankValidator" => Arc::new(blank::BlankValidator),
        "CallbackValidator" => Arc::new(callback::CallbackValidator),
        "CardSchemeValidator" => Arc::new(card_scheme::CardSchemeValidator),
        "CharsetValidator" => Arc::new(charset::CharsetValidator),
        "ChoiceValidator" => Arc::new(choice::ChoiceValidator),
        "CidrValidator" => Arc::new(cidr::CidrValidator),
        "CollectionValidator" => Arc::new(collection::CollectionValidator),
        "CompoundValidator" => Arc::new(compound::CompoundValidator),
        "CountValidator" => Arc::new(count::CountValidator),
        "CountryValidator" => Arc::new(country::CountryValidator),
        "CssColorValidator" => Arc::new(css_color::CssColorValidator),
        "CurrencyValidator" => Arc::new(currency::CurrencyValidator),
        "DateTimeValidator" => Arc::new(date_time::DateTimeValidator),
        "DateValidator" => Arc::new(date::DateValidator),
        "DivisibleByValidator" => Arc::new(divisible_by::DivisibleByValidator::default()),
        "EmailValidator" => Arc::new(email::EmailValidator::default()),
        "EqualToValidator" => Arc::new(comparisons::EqualToValidator::default()),
        "ExpressionValidator" => Arc::new(expression::ExpressionValidator::default()),
        "ExpressionSyntaxValidator" => {
            Arc::new(expression_syntax::ExpressionSyntaxValidator::default())
        }
        "FileValidator" => Arc::new(file::FileValidator),
        "GreaterThanOrEqualValidator" => {
            Arc::new(comparisons::GreaterThanOrEqualValidator::default())
        }
        "GreaterThanValidator" => Arc::new(comparisons::GreaterThanValidator::default()),
        "HostnameValidator" => Arc::new(hostname::HostnameValidator),
        "IbanValidator" => Arc::new(iban::IbanValidator),
        "IdenticalToValidator" => Arc::new(comparisons::IdenticalToValidator::default()),
        "ImageValidator" => Arc::new(image::ImageValidator),
        "IpValidator" => Arc::new(ip::IpValidator),
        "IsFalseValidator" => Arc::new(is_false::IsFalseValidator),
        "IsNullValidator" => Arc::new(is_null::IsNullValidator),
        "IsTrueValidator" => Arc::new(is_true::IsTrueValidator),
        "IsbnValidator" => Arc::new(isbn::IsbnValidator),
        "IsinValidator" => Arc::new(isin::IsinValidator),
        "IssnValidator" => Arc::new(issn::IssnValidator),
        "JsonValidator" => Arc::new(json::JsonValidator),
        "LanguageValidator" => Arc::new(language::LanguageValidator),
        "LengthValidator" => Arc::new(length::LengthValidator),
        "LessThanOrEqualValidator" => Arc::new(comparisons::LessThanOrEqualValidator::default()),
        "LessThanValidator" => Arc::new(comparisons::LessThanValidator::default()),
        "LocaleValidator" => Arc::new(locale::LocaleValidator),
        "LuhnValidator" => Arc::new(luhn::LuhnValidator),
        "MacAddressValidator" => Arc::new(mac_address::MacAddressValidator),
        "NoSuspiciousCharactersValidator" => {
            Arc::new(no_suspicious_characters::NoSuspiciousCharactersValidator::default())
        }
        "NotBlankValidator" => Arc::new(not_blank::NotBlankValidator),
        "NotCompromisedPasswordValidator" => {
            Arc::new(not_compromised_password::NotCompromisedPasswordValidator::default())
        }
        "NotEqualToValidator" => Arc::new(comparisons::NotEqualToValidator::default()),
        "NotIdenticalToValidator" => Arc::new(comparisons::NotIdenticalToValidator::default()),
        "NotNullValidator" => Arc::new(not_null::NotNullValidator),
        "PasswordStrengthValidator" => {
            Arc::new(password_strength::PasswordStrengthValidator::default())
        }
        "RangeValidator" => Arc::new(range::RangeValidator::default()),
        "RegexValidator" => Arc::new(regex::RegexValidator),
        "SequentiallyValidator" => Arc::new(sequentially::SequentiallyValidator),
        "TimeValidator" => Arc::new(time::TimeValidator),
        "TimezoneValidator" => Arc::new(timezone::TimezoneValidator),
        "TypeValidator" => Arc::new(type_constraint::TypeValidator),
        "UlidValidator" => Arc::new(ulid::UlidValidator),
        "UniqueValidator" => Arc::new(unique::UniqueValidator),
        "UrlValidator" => Arc::new(url::UrlValidator),
        "UuidValidator" => Arc::new(uuid::UuidValidator),
        "ValidValidator" => Arc::new(valid::ValidValidator),
        "AudioValidator" => Arc::new(audio::AudioValidator),
        "CronValidator" => Arc::new(cron::CronValidator),
        "VideoValidator" => Arc::new(video::VideoValidator),
        "WeekValidator" => Arc::new(week::WeekValidator),
        "XmlValidator" => Arc::new(xml::XmlValidator),
        "YamlValidator" => Arc::new(yaml::YamlValidator::default()),
        "WhenValidator" => Arc::new(when::WhenValidator::default()),
        "WordCountValidator" => Arc::new(word_count::WordCountValidator),
        _ => return None,
    };
    Some(validator)
}

/// `foreach ($value as $key => $element)` for an array or a
/// `\Traversable`; `None` for any other value.
pub fn iterate(value: &Value) -> Result<Option<Vec<(Value, Value)>>, Error> {
    match value {
        Value::Array(array) => Ok(Some(
            array
                .iter()
                .map(|(key, element)| (Value::from(key.clone()), element.clone()))
                .collect(),
        )),
        Value::Object(object) if object.instance_of("Traversable") => match object.traverse() {
            Some(result) => result.map(Some).map_err(Error::php),
            None => Ok(Some(Vec::new())),
        },
        _ => Ok(None),
    }
}

/// `$this->getPropertyAccessor()->getValue($object, $propertyPath)` on
/// the validated object, as Range and the comparison constraints read
/// their limit: `None` when there is no object, `null` for an
/// uninitialized property, and a `ConstraintDefinitionException` naming
/// `constraint` for a path that does not exist.
pub(crate) fn property_path_value(
    context: &ExecutionContext,
    property_path: &str,
    constraint: &str,
) -> Result<Option<Value>, Error> {
    let Some(object) = context.get_object() else {
        return Ok(None);
    };
    let accessor = PropertyAccess::create_property_accessor();
    match accessor.get_value(&Value::Object(object.clone()), property_path.into()) {
        Ok(value) => Ok(Some(value)),
        Err(error) => match error.class {
            AccessClass::NoSuchProperty => Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "Invalid property path \"{property_path}\" provided to \"{constraint}\" constraint: {}",
                    error.message
                ),
            )),
            AccessClass::UninitializedProperty => Ok(Some(Value::Null)),
            AccessClass::Php(thrown) => Err(Error::php(thrown)),
            _ => Err(Error::new(Class::Runtime, error.message)),
        },
    }
}

/// A `string|array` option of names: one name or a list of names
/// (`Type`'s `$type`, `CardScheme`'s `$schemes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Names {
    One(String),
    Many(Vec<String>),
}

impl Names {
    /// `(array) $option`.
    pub fn as_slice(&self) -> &[String] {
        match self {
            Self::One(name) => std::slice::from_ref(name),
            Self::Many(names) => names,
        }
    }

    /// The option as PHP has it.
    pub fn to_value(&self) -> Value {
        match self {
            Self::One(name) => Value::from(name.as_str()),
            Self::Many(names) => Value::Array(
                (0_i64..)
                    .zip(names.iter().map(|name| Value::from(name.as_str())))
                    .collect(),
            ),
        }
    }
}

impl From<&str> for Names {
    fn from(name: &str) -> Self {
        Self::One(name.to_owned())
    }
}

impl<const N: usize> From<[&str; N]> for Names {
    fn from(names: [&str; N]) -> Self {
        Self::Many(names.iter().map(|&name| name.to_owned()).collect())
    }
}

/// `if (!$constraint instanceof T) throw new UnexpectedTypeException(...)`.
pub fn expect_constraint<T: Constraint + ClassName>(
    constraint: &dyn Constraint,
) -> Result<&T, Error> {
    constraint
        .downcast_ref::<T>()
        .ok_or_else(|| Error::unexpected_constraint(constraint.class(), T::NAME))
}

/// The class name of a constraint type.
pub trait ClassName {
    const NAME: &'static str;
}

/// The `$payload` and `$groups` constructor arguments every constraint
/// takes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Common {
    pub groups: Option<Vec<String>>,
    pub payload: Value,
}

/// A constraint whose only own option is its message
/// (`__construct(?string $message, ?array $groups, mixed $payload)`):
/// the struct, its validator's name and its error codes.
macro_rules! message_constraint {
    (
        $(#[$doc:meta])*
        $name:ident, $class:literal, $message:literal, [$(($const:ident, $code:literal)),* $(,)?]
    ) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            pub base: $crate::constraint::ConstraintBase,
            pub message: String,
        }

        impl $name {
            pub const CLASS: &'static str = concat!("Symfony\\Component\\Validator\\Constraints\\", $class);
            $(pub const $const: &'static str = $code;)*
            /// `ERROR_NAMES`.
            pub const ERROR_NAMES: &'static [(&'static str, &'static str)] =
                &[$(($code, stringify!($const))),*];
            /// The default message.
            pub const MESSAGE: &'static str = $message;

            /// `new $name(message: $message, groups: ..., payload: ...)`.
            pub fn new(message: Option<&str>, common: $crate::constraints::Common) -> Self {
                Self {
                    base: $crate::constraint::ConstraintBase::new(common.groups, common.payload),
                    message: message.unwrap_or($message).to_owned(),
                }
            }

            /// The constraint with its defaults.
            pub fn default_constraint() -> Self {
                Self::new(None, $crate::constraints::Common::default())
            }

            /// `(array) $constraint`.
            pub fn php_properties(&self) -> ::php2rs_compatibility_tools::value::PhpArray {
                let mut properties = ::php2rs_compatibility_tools::value::PhpArray::new();
                self.base.properties(&mut properties);
                properties.insert("message", ::php2rs_compatibility_tools::value::Value::from(self.message.as_str()));
                properties
            }
        }

        impl $crate::constraints::ClassName for $name {
            const NAME: &'static str = Self::CLASS;
        }

        $crate::constraint!($name {
            fn error_names(&self) -> &'static [(&'static str, &'static str)] {
                Self::ERROR_NAMES
            }
        });
    };
}

pub(crate) use message_constraint;

/// The `normalizer` option: a callable applied to a string value before it
/// is checked.
#[derive(Clone)]
pub struct Normalizer {
    function: Arc<NormalizerFn>,
    name: Option<&'static str>,
}

/// The function of a [`Normalizer`].
pub type NormalizerFn =
    dyn Fn(&php2rs_compatibility_tools::value::PhpString) -> Result<Value, Error> + Send + Sync;

impl Normalizer {
    pub fn new(
        normalizer: impl Fn(&php2rs_compatibility_tools::value::PhpString) -> Result<Value, Error>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            function: Arc::new(normalizer),
            name: None,
        }
    }

    /// The `'trim'` callable.
    pub fn trim() -> Self {
        Self {
            name: Some("trim"),
            ..Self::new(|s| {
                Ok(Value::String(
                    php2rs_compatibility_tools::value::PhpString::from(
                        php2rs_compatibility_tools::value::string::trim(s.as_bytes()).to_vec(),
                    ),
                ))
            })
        }
    }

    /// The function name, for a callable given as a string such as
    /// `'trim'`.
    pub fn name(&self) -> Option<&'static str> {
        self.name
    }

    /// The option as PHP keeps it in the constraint's property: the
    /// function name (`'trim'`), or a `Closure` for another callable.
    pub fn to_value(normalizer: Option<&Self>) -> Value {
        match normalizer {
            None => Value::Null,
            Some(normalizer) => normalizer
                .name
                .map_or_else(|| normalizer.closure(), Value::from),
        }
    }

    /// `$normalizer(...)`: the callable as a `Closure` object.
    pub fn closure(&self) -> Value {
        let function = Arc::clone(&self.function);
        php2rs_compatibility_tools::value::object::Closure::object(move |arguments| {
            let value = arguments
                .first()
                .and_then(Value::to_php_string)
                .unwrap_or_default();
            function(&value).unwrap_or(Value::Null)
        })
    }

    /// `($normalizer)($value)`.
    pub fn call(
        &self,
        value: &php2rs_compatibility_tools::value::PhpString,
    ) -> Result<Value, Error> {
        (self.function)(value)
    }
}

impl std::fmt::Debug for Normalizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Normalizer")
    }
}

/// Callables are equal when they are the same callable.
impl PartialEq for Normalizer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.function, &other.function)
            || (self.name.is_some() && self.name == other.name)
    }
}
