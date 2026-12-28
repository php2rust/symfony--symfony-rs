//! Port of Symfony\Component\Serializer\Exception\*.php: the component's
//! exception classes and their marker interface.
//!
//! PHP's exceptions form a class hierarchy that callers test with
//! `instanceof`; here one [`Error`] carries its [`Class`], and
//! [`Error::is_a`] answers those tests. What an object's method, a
//! callback or the engine throws (a `TypeError`, a user exception, a
//! property-access exception) passes through as [`Class::Php`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Exception/ExceptionInterface.php Exception/BadMethodCallException.php Exception/CircularReferenceException.php Exception/ExtraAttributesException.php Exception/InvalidArgumentException.php Exception/LogicException.php Exception/MappingException.php Exception/MissingConstructorArgumentsException.php Exception/NotEncodableValueException.php Exception/NotNormalizableValueException.php Exception/PartialDenormalizationException.php Exception/RuntimeException.php Exception/UnexpectedPropertyException.php Exception/UnexpectedValueException.php Exception/UnsupportedException.php Exception/UnsupportedFormatException.php

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

/// The namespace of the component's exceptions.
pub const NAMESPACE: &str = "Symfony\\Component\\Serializer\\Exception\\";

/// The class of an [`Error`], with the properties of that class.
#[derive(Debug, Clone, PartialEq)]
pub enum Class {
    /// `BadMethodCallException` (extends `\BadMethodCallException`).
    BadMethodCall,
    /// `CircularReferenceException` (extends `RuntimeException`).
    CircularReference,
    /// `ExtraAttributesException` (extends `RuntimeException`).
    ExtraAttributes { extra_attributes: Vec<String> },
    /// `InvalidArgumentException` (extends `\InvalidArgumentException`).
    InvalidArgument,
    /// `LogicException` (extends `\LogicException`).
    Logic,
    /// `MappingException` (extends `RuntimeException`).
    Mapping,
    /// `MissingConstructorArgumentsException` (extends
    /// `RuntimeException`).
    MissingConstructorArguments {
        missing_arguments: Vec<String>,
        class: Option<String>,
    },
    /// `NotEncodableValueException` (extends `UnexpectedValueException`).
    NotEncodableValue,
    /// `NotNormalizableValueException` (extends
    /// `UnexpectedValueException`).
    NotNormalizableValue(NotNormalizable),
    /// `PartialDenormalizationException` (extends
    /// `UnexpectedValueException`).
    PartialDenormalization(Box<Partial>),
    /// `RuntimeException` (extends `\RuntimeException`).
    Runtime,
    /// `UnexpectedPropertyException` (extends `\UnexpectedValueException`).
    UnexpectedProperty { property: String },
    /// `UnexpectedValueException` (extends `\UnexpectedValueException`).
    UnexpectedValue,
    /// `UnsupportedException` (extends `InvalidArgumentException`).
    Unsupported,
    /// `UnsupportedFormatException` (extends `NotEncodableValueException`).
    UnsupportedFormat,
    /// What PHP code threw, as it was thrown.
    Php(Box<Thrown>),
    /// What the property accessor threw, as it was thrown.
    PropertyAccess(Box<symfony_property_access::Error>),
}

/// The properties of a `NotNormalizableValueException`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotNormalizable {
    /// `getCurrentType()`.
    pub current_type: Option<String>,
    /// `getExpectedTypes()`.
    pub expected_types: Option<Vec<String>>,
    /// `getPath()`.
    pub path: Option<String>,
    /// `canUseMessageForUser()`.
    pub use_message_for_user: bool,
}

/// The properties of a `PartialDenormalizationException`.
#[derive(Debug, Clone, PartialEq)]
pub struct Partial {
    /// `getData()`.
    pub data: Value,
    /// `getNotNormalizableValueErrors()`.
    pub not_normalizable_errors: Vec<Error>,
    /// `getExtraAttributesError()`.
    pub extra_attributes_error: Option<Error>,
}

impl Class {
    /// The short class name of one of the component's classes, `None` for
    /// [`Class::Php`].
    const fn short_name(&self) -> Option<&'static str> {
        Some(match self {
            Self::BadMethodCall => "BadMethodCallException",
            Self::CircularReference => "CircularReferenceException",
            Self::ExtraAttributes { .. } => "ExtraAttributesException",
            Self::InvalidArgument => "InvalidArgumentException",
            Self::Logic => "LogicException",
            Self::Mapping => "MappingException",
            Self::MissingConstructorArguments { .. } => "MissingConstructorArgumentsException",
            Self::NotEncodableValue => "NotEncodableValueException",
            Self::NotNormalizableValue(_) => "NotNormalizableValueException",
            Self::PartialDenormalization(_) => "PartialDenormalizationException",
            Self::Runtime => "RuntimeException",
            Self::UnexpectedProperty { .. } => "UnexpectedPropertyException",
            Self::UnexpectedValue => "UnexpectedValueException",
            Self::Unsupported => "UnsupportedException",
            Self::UnsupportedFormat => "UnsupportedFormatException",
            Self::Php(_) | Self::PropertyAccess(_) => return None,
        })
    }

    /// The class name, as `$e::class` gives it.
    pub fn name(&self) -> String {
        match (self, self.short_name()) {
            (Self::Php(thrown), _) => thrown.class.clone(),
            (Self::PropertyAccess(error), _) => error.class_name(),
            (_, Some(short)) => format!("{NAMESPACE}{short}"),
            (_, None) => String::new(),
        }
    }

    /// The class and its parents, short names for this component's
    /// classes and `\`-prefixed names for PHP's own.
    fn ancestry(&self) -> &'static [&'static str] {
        match self {
            Self::BadMethodCall => &[
                "BadMethodCallException",
                "\\BadMethodCallException",
                "\\LogicException",
            ],
            Self::CircularReference => &[
                "CircularReferenceException",
                "RuntimeException",
                "\\RuntimeException",
            ],
            Self::ExtraAttributes { .. } => &[
                "ExtraAttributesException",
                "RuntimeException",
                "\\RuntimeException",
            ],
            Self::InvalidArgument => &[
                "InvalidArgumentException",
                "\\InvalidArgumentException",
                "\\LogicException",
            ],
            Self::Logic => &["LogicException", "\\LogicException"],
            Self::Mapping => &["MappingException", "RuntimeException", "\\RuntimeException"],
            Self::MissingConstructorArguments { .. } => &[
                "MissingConstructorArgumentsException",
                "RuntimeException",
                "\\RuntimeException",
            ],
            Self::NotEncodableValue => &[
                "NotEncodableValueException",
                "UnexpectedValueException",
                "\\UnexpectedValueException",
                "\\RuntimeException",
            ],
            Self::NotNormalizableValue(_) => &[
                "NotNormalizableValueException",
                "UnexpectedValueException",
                "\\UnexpectedValueException",
                "\\RuntimeException",
            ],
            Self::PartialDenormalization(_) => &[
                "PartialDenormalizationException",
                "UnexpectedValueException",
                "\\UnexpectedValueException",
                "\\RuntimeException",
            ],
            Self::Runtime => &["RuntimeException", "\\RuntimeException"],
            Self::UnexpectedProperty { .. } => &[
                "UnexpectedPropertyException",
                "\\UnexpectedValueException",
                "\\RuntimeException",
            ],
            Self::UnexpectedValue => &[
                "UnexpectedValueException",
                "\\UnexpectedValueException",
                "\\RuntimeException",
            ],
            Self::Unsupported => &[
                "UnsupportedException",
                "InvalidArgumentException",
                "\\InvalidArgumentException",
                "\\LogicException",
            ],
            Self::UnsupportedFormat => &[
                "UnsupportedFormatException",
                "NotEncodableValueException",
                "UnexpectedValueException",
                "\\UnexpectedValueException",
                "\\RuntimeException",
            ],
            Self::Php(_) | Self::PropertyAccess(_) => &[],
        }
    }
}

/// PHP's own exception classes and their parents.
fn php_ancestry(class: &str) -> &'static [&'static str] {
    match class.trim_start_matches('\\') {
        "ArgumentCountError" => &["ArgumentCountError", "TypeError", "Error"],
        "TypeError" => &["TypeError", "Error"],
        "ValueError" => &["ValueError", "Error"],
        "Error" => &["Error"],
        "LogicException" => &["LogicException", "Exception"],
        "BadMethodCallException" => &[
            "BadMethodCallException",
            "BadFunctionCallException",
            "LogicException",
            "Exception",
        ],
        "InvalidArgumentException" => &["InvalidArgumentException", "LogicException", "Exception"],
        "DomainException" => &["DomainException", "LogicException", "Exception"],
        "RuntimeException" => &["RuntimeException", "Exception"],
        "UnexpectedValueException" => {
            &["UnexpectedValueException", "RuntimeException", "Exception"]
        }
        "Exception" => &["Exception"],
        _ => &[],
    }
}

/// An exception the serializer throws.
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub class: Class,
    pub message: String,
    pub code: i64,
    pub previous: Option<Box<Self>>,
}

impl Error {
    pub fn new(class: Class, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
            code: 0,
            previous: None,
        }
    }

    /// The exception with `previous` chained.
    #[must_use]
    pub fn with_previous(mut self, previous: Self) -> Self {
        self.previous = Some(Box::new(previous));
        self
    }

    /// The exception with code `code`.
    #[must_use]
    pub const fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }

    /// `new InvalidArgumentException($message)`.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(Class::InvalidArgument, message)
    }

    /// `new LogicException($message)`.
    pub fn logic(message: impl Into<String>) -> Self {
        Self::new(Class::Logic, message)
    }

    /// `new RuntimeException($message)`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(Class::Runtime, message)
    }

    /// `new UnexpectedValueException($message)`.
    pub fn unexpected_value(message: impl Into<String>) -> Self {
        Self::new(Class::UnexpectedValue, message)
    }

    /// `new BadMethodCallException($message)`.
    pub fn bad_method_call(message: impl Into<String>) -> Self {
        Self::new(Class::BadMethodCall, message)
    }

    /// `new MappingException($message)`.
    pub fn mapping(message: impl Into<String>) -> Self {
        Self::new(Class::Mapping, message)
    }

    /// `new NotEncodableValueException($message)`.
    pub fn not_encodable(message: impl Into<String>) -> Self {
        Self::new(Class::NotEncodableValue, message)
    }

    /// `new NotNormalizableValueException($message)`: no current type,
    /// expected types or path.
    pub fn not_normalizable(message: impl Into<String>) -> Self {
        Self::new(
            Class::NotNormalizableValue(NotNormalizable::default()),
            message,
        )
    }

    /// `NotNormalizableValueException::createForUnexpectedDataType($message,
    /// $data, $expectedTypes, $path, $useMessageForUser)`.
    pub fn for_unexpected_data_type(
        message: impl Into<String>,
        data: &Value,
        expected_types: &[&str],
        path: Option<&str>,
        use_message_for_user: bool,
    ) -> Self {
        Self::new(
            Class::NotNormalizableValue(NotNormalizable {
                current_type: Some(data.debug_type()),
                expected_types: Some(expected_types.iter().map(|&t| t.to_owned()).collect()),
                path: path.map(str::to_owned),
                use_message_for_user,
            }),
            message,
        )
    }

    /// `new ExtraAttributesException($extraAttributes)`.
    pub fn extra_attributes(extra_attributes: Vec<String>) -> Self {
        let message = format!(
            "Extra attributes are not allowed (\"{}\" {} unknown).",
            extra_attributes.join("\", \""),
            if extra_attributes.len() > 1 {
                "are"
            } else {
                "is"
            }
        );
        Self::new(Class::ExtraAttributes { extra_attributes }, message)
    }

    /// `new MissingConstructorArgumentsException($message, 0, null,
    /// $missingArguments, $class)`.
    pub fn missing_constructor_arguments(
        message: impl Into<String>,
        missing_arguments: Vec<String>,
        class: Option<String>,
    ) -> Self {
        Self::new(
            Class::MissingConstructorArguments {
                missing_arguments,
                class,
            },
            message,
        )
    }

    /// `new PartialDenormalizationException($data, $notNormalizableErrors,
    /// $extraAttributesErrors)`.
    pub fn partial_denormalization(
        data: Value,
        not_normalizable_errors: Vec<Self>,
        extra_attributes_errors: &[Self],
    ) -> Self {
        let extra_attributes: Vec<String> = extra_attributes_errors
            .iter()
            .flat_map(|error| error.get_extra_attributes().unwrap_or_default().to_vec())
            .collect();
        let extra_attributes_error =
            (!extra_attributes.is_empty()).then(|| Self::extra_attributes(extra_attributes));
        Self::new(
            Class::PartialDenormalization(Box::new(Partial {
                data,
                not_normalizable_errors,
                extra_attributes_error,
            })),
            "",
        )
    }

    /// `new UnexpectedPropertyException($property)`.
    pub fn unexpected_property(property: &str) -> Self {
        Self::new(
            Class::UnexpectedProperty {
                property: property.to_owned(),
            },
            format!("Property is not allowed (\"{property}\" is unknown)."),
        )
    }

    /// What PHP code threw, passed through.
    pub fn php(thrown: Thrown) -> Self {
        let message = thrown.message.to_string_lossy().into_owned();
        let code = thrown.code;
        Self::new(Class::Php(Box::new(thrown)), message).with_code(code)
    }

    /// The class name, as `$e::class` gives it.
    pub fn class_name(&self) -> String {
        self.class.name()
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &str {
        &self.message
    }

    /// `getPrevious()`.
    pub fn get_previous(&self) -> Option<&Self> {
        self.previous.as_deref()
    }

    /// The properties of a `NotNormalizableValueException`.
    pub const fn not_normalizable_value(&self) -> Option<&NotNormalizable> {
        match &self.class {
            Class::NotNormalizableValue(n) => Some(n),
            _ => None,
        }
    }

    /// `getPath()` of a `NotNormalizableValueException`.
    pub fn get_path(&self) -> Option<&str> {
        self.not_normalizable_value()?.path.as_deref()
    }

    /// `getExtraAttributes()` of an `ExtraAttributesException`.
    pub fn get_extra_attributes(&self) -> Option<&[String]> {
        match &self.class {
            Class::ExtraAttributes { extra_attributes } => Some(extra_attributes),
            _ => None,
        }
    }

    /// The properties of a `PartialDenormalizationException`.
    pub fn partial(&self) -> Option<&Partial> {
        match &self.class {
            Class::PartialDenormalization(p) => Some(p),
            _ => None,
        }
    }

    /// `$e instanceof $class`: `class` is a full name
    /// (`Symfony\Component\Serializer\Exception\RuntimeException`,
    /// `TypeError`, `\Throwable`, ...).
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        if class.eq_ignore_ascii_case(&self.class.name()) || class.eq_ignore_ascii_case("Throwable")
        {
            return true;
        }
        if let Class::PropertyAccess(error) = &self.class {
            return error.is_a(class);
        }
        if let Class::Php(thrown) = &self.class {
            return php_ancestry(&thrown.class)
                .iter()
                .any(|ancestor| ancestor.eq_ignore_ascii_case(class));
        }
        if class.eq_ignore_ascii_case(&format!("{NAMESPACE}ExceptionInterface"))
            || class.eq_ignore_ascii_case("Exception")
        {
            return true;
        }
        self.class.ancestry().iter().any(|ancestor| {
            let full = match ancestor.strip_prefix('\\') {
                Some(global) => global.to_owned(),
                None => format!("{NAMESPACE}{ancestor}"),
            };
            full.eq_ignore_ascii_case(class)
        })
    }

    /// `$e instanceof ExceptionInterface`.
    pub fn is_serializer_exception(&self) -> bool {
        !matches!(self.class, Class::Php(_) | Class::PropertyAccess(_))
    }

    /// The exception as PHP code sees it.
    pub fn to_thrown(&self) -> Thrown {
        if let Class::Php(thrown) = &self.class {
            return (**thrown).clone();
        }
        if let Class::PropertyAccess(error) = &self.class {
            return error.to_thrown();
        }
        let mut thrown = Thrown::new(self.class.name(), self.message.as_str(), self.code);
        thrown.previous = self.previous.as_ref().map(|p| Box::new(p.to_thrown()));
        thrown
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.class.name(), self.message)
    }
}

impl std::error::Error for Error {}

impl From<symfony_property_access::Error> for Error {
    fn from(error: symfony_property_access::Error) -> Self {
        if let symfony_property_access::Class::Php(thrown) = error.class {
            return Self::php(thrown);
        }
        let message = error.message.clone();
        Self::new(Class::PropertyAccess(Box::new(error)), message)
    }
}

impl Error {
    /// `$e instanceof <PropertyAccess>\Exception\$short`.
    pub fn is_property_access(&self, short: &str) -> bool {
        self.is_a(&format!(
            "Symfony\\Component\\PropertyAccess\\Exception\\{short}"
        ))
    }
}

impl From<symfony_type_info::Exception> for Error {
    fn from(exception: symfony_type_info::Exception) -> Self {
        Self::php(Thrown::new(exception.class(), exception.message(), 0))
    }
}

impl From<Thrown> for Error {
    fn from(thrown: Thrown) -> Self {
        Self::php(thrown)
    }
}

/// The serializer's result type.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// A serializer exception as a PHP object: what a `catch` gives to PHP
/// code, and what a kernel exception holds as its previous one
/// (`ProblemNormalizer` reads it back with [`ErrorObject::error_of`]).
#[derive(Debug, Clone)]
pub struct ErrorObject {
    error: Error,
    class: String,
}

impl ErrorObject {
    /// The exception as a PHP value.
    pub fn value(error: Error) -> Value {
        let class = error.class_name();
        Value::new_object(Self { error, class })
    }

    /// The exception a value made by [`ErrorObject::value`] holds.
    pub fn error_of(value: &Value) -> Option<&Error> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| &object.error)
    }
}

impl php2rs_compatibility_tools::value::PhpObject for ErrorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.error.is_a(class)
    }

    fn methods(&self) -> Vec<String> {
        ["getMessage", "getCode", "getPrevious"]
            .iter()
            .map(|m| (*m).to_owned())
            .collect()
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getmessage" => Value::from(self.error.message.as_str()),
            "getcode" => Value::Int(self.error.code),
            "getprevious" => self
                .error
                .previous
                .as_ref()
                .map_or(Value::Null, |p| Self::value((**p).clone())),
            _ => return None,
        }))
    }
}
