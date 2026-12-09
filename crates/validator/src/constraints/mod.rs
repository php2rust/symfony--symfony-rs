//! Port of Symfony\Component\Validator\Constraints: the built-in
//! constraints and their validators. Each module ports a constraint and
//! its validator.
//!
//! Upstream: none

pub mod all;
pub mod auto_mapping;
pub mod blank;
pub mod callback;
pub mod cascade;
pub mod collection;
pub mod composite;
pub mod existence;
pub mod group_sequence;
pub mod is_false;
pub mod is_null;
pub mod is_true;
pub mod length;
pub mod not_blank;
pub mod not_null;
pub mod range;
pub mod traverse;
pub mod valid;

use std::sync::Arc;

use php_value::Value;

use crate::constraint::Constraint;
use crate::constraint_validator_factory::ConstraintValidatorRef;
use crate::exception::Error;

/// The namespace of the built-in constraints.
pub const NAMESPACE: &str = "Symfony\\Component\\Validator\\Constraints\\";

/// `new $class()` for the validator class `class` of a built-in
/// constraint.
pub fn new_validator(class: &str) -> Option<ConstraintValidatorRef> {
    let short = class.trim_start_matches('\\').strip_prefix(NAMESPACE)?;
    let validator: ConstraintValidatorRef = match short {
        "AllValidator" => Arc::new(all::AllValidator),
        "BlankValidator" => Arc::new(blank::BlankValidator),
        "CallbackValidator" => Arc::new(callback::CallbackValidator),
        "CollectionValidator" => Arc::new(collection::CollectionValidator),
        "IsFalseValidator" => Arc::new(is_false::IsFalseValidator),
        "IsNullValidator" => Arc::new(is_null::IsNullValidator),
        "IsTrueValidator" => Arc::new(is_true::IsTrueValidator),
        "LengthValidator" => Arc::new(length::LengthValidator),
        "NotBlankValidator" => Arc::new(not_blank::NotBlankValidator),
        "NotNullValidator" => Arc::new(not_null::NotNullValidator),
        "RangeValidator" => Arc::new(range::RangeValidator::default()),
        "ValidValidator" => Arc::new(valid::ValidValidator),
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
            pub fn php_properties(&self) -> ::php_value::PhpArray {
                let mut properties = ::php_value::PhpArray::new();
                self.base.properties(&mut properties);
                properties.insert("message", ::php_value::Value::from(self.message.as_str()));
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
pub struct Normalizer(Arc<NormalizerFn>);

/// The function of a [`Normalizer`].
pub type NormalizerFn = dyn Fn(&php_value::PhpString) -> Result<Value, Error> + Send + Sync;

impl Normalizer {
    pub fn new(
        normalizer: impl Fn(&php_value::PhpString) -> Result<Value, Error> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(normalizer))
    }

    /// The `'trim'` callable.
    pub fn trim() -> Self {
        Self::new(|s| {
            Ok(Value::String(php_value::PhpString::from(
                php_value::string::trim(s.as_bytes()).to_vec(),
            )))
        })
    }

    /// `($normalizer)($value)`.
    pub fn call(&self, value: &php_value::PhpString) -> Result<Value, Error> {
        (self.0)(value)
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
        Arc::ptr_eq(&self.0, &other.0)
    }
}
