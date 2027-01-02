//! The exceptions of the component as PHP objects: what a `catch` gives to
//! PHP code, what PHP code makes with `new`, and what a kernel exception
//! holds as its previous one (`ProblemNormalizer` reads it back with
//! [`ErrorObject::error_of`]).
//!
//! Upstream: src/Symfony/Component/Serializer/Exception

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value, ops};

use super::{Class, Error, NAMESPACE, NotNormalizable};

/// What a PHP method gives or throws.
type Outcome = std::result::Result<Value, Thrown>;

/// A serializer exception as a PHP object.
#[derive(Debug, Clone)]
pub struct ErrorObject {
    error: Error,
    class: String,
}

/// The methods of `\Exception`.
const METHODS: &[&str] = &[
    "getMessage",
    "getCode",
    "getPrevious",
    "getFile",
    "getLine",
    "getTrace",
    "getTraceAsString",
];

/// The text of the argument at `index`, `None` for `null`.
fn text(arguments: &[Value], index: usize) -> Option<String> {
    let text = arguments.get(index)?.to_php_string_or_stringable()?;
    let given = !arguments[index].is_null();
    given.then(|| text.to_string_lossy().into_owned())
}

/// The texts of the array at `index`, `None` when it is no array.
fn texts(arguments: &[Value], index: usize) -> Option<Vec<String>> {
    let texts = arguments.get(index)?.as_array()?.values();
    let texts = texts.filter_map(Value::to_php_string_or_stringable);
    Some(
        texts
            .map(|text| text.to_string_lossy().into_owned())
            .collect(),
    )
}

fn list(texts: &[String]) -> Value {
    PhpArray::list(texts.iter().map(|text| text.as_str().into())).into()
}

fn optional(text: Option<&str>) -> Value {
    text.map_or(Value::Null, Value::from)
}

/// The exception that `value` is.
fn error(value: &Value) -> Option<Error> {
    let object = value.as_object()?;
    Some(Error::php(Thrown::from_object(object.clone())))
}

/// The exceptions of the array at `index`.
fn errors(arguments: &[Value], index: usize) -> Vec<Error> {
    let errors = arguments.get(index).and_then(Value::as_array);
    errors.map_or_default(|errors| errors.values().filter_map(error).collect())
}

/// The class `$class` of the component whose constructor takes a message, a
/// code and a previous exception.
fn plain(class: &str) -> Option<Class> {
    let class = class.trim_start_matches('\\').strip_prefix(NAMESPACE)?;
    [
        Class::BadMethodCall,
        Class::CircularReference,
        Class::InvalidArgument,
        Class::Logic,
        Class::Mapping,
        Class::NotEncodableValue,
        Class::Runtime,
        Class::UnexpectedValue,
        Class::Unsupported,
        Class::UnsupportedFormat,
    ]
    .into_iter()
    .find(|known| known.short_name() == Some(class))
}

impl ErrorObject {
    /// The classes of the component that [`Self::construct`] makes.
    pub const CLASSES: [&'static str; 15] = [
        "Symfony\\Component\\Serializer\\Exception\\BadMethodCallException",
        "Symfony\\Component\\Serializer\\Exception\\CircularReferenceException",
        "Symfony\\Component\\Serializer\\Exception\\ExtraAttributesException",
        "Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException",
        "Symfony\\Component\\Serializer\\Exception\\LogicException",
        "Symfony\\Component\\Serializer\\Exception\\MappingException",
        "Symfony\\Component\\Serializer\\Exception\\MissingConstructorArgumentsException",
        "Symfony\\Component\\Serializer\\Exception\\NotEncodableValueException",
        "Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException",
        "Symfony\\Component\\Serializer\\Exception\\PartialDenormalizationException",
        "Symfony\\Component\\Serializer\\Exception\\RuntimeException",
        "Symfony\\Component\\Serializer\\Exception\\UnexpectedPropertyException",
        "Symfony\\Component\\Serializer\\Exception\\UnexpectedValueException",
        "Symfony\\Component\\Serializer\\Exception\\UnsupportedException",
        "Symfony\\Component\\Serializer\\Exception\\UnsupportedFormatException",
    ];

    pub(super) fn new(error: Error) -> Self {
        let class = error.class_name();
        Self { error, class }
    }

    /// The exception as a PHP value: the object that PHP code threw, if it
    /// has one.
    #[must_use]
    pub fn value(error: Error) -> Value {
        if let Class::Php(thrown) = &error.class
            && let Some(object) = &thrown.object
        {
            return Value::Object(object.clone());
        }
        Value::new_object(Self::new(error))
    }

    /// The exception that an object made by [`ErrorObject::value`] holds.
    #[must_use]
    pub fn of(object: &Object) -> Option<&Error> {
        object.downcast_ref::<Self>().map(|object| &object.error)
    }

    /// The exception a value made by [`ErrorObject::value`] holds.
    #[must_use]
    pub fn error_of(value: &Value) -> Option<&Error> {
        Self::of(value.as_object()?)
    }

    /// `new $class(...$arguments)`, `None` for a class that is not in
    /// [`Self::CLASSES`].
    #[must_use]
    pub fn construct(class: &str, arguments: &[Value]) -> Option<Value> {
        let message = || text(arguments, 0).unwrap_or_default();
        let (mut error, previous) = if let Some(class) = plain(class) {
            (Error::new(class, message()), 2)
        } else {
            match class.trim_start_matches('\\').strip_prefix(NAMESPACE)? {
                "ExtraAttributesException" => {
                    let attributes = texts(arguments, 0).unwrap_or_default();
                    (Error::extra_attributes(attributes), 1)
                }
                "MissingConstructorArgumentsException" => {
                    let missing = texts(arguments, 3).unwrap_or_default();
                    let class = text(arguments, 4);
                    (
                        Error::missing_constructor_arguments(message(), missing, class),
                        2,
                    )
                }
                "NotNormalizableValueException" => {
                    let details = NotNormalizable {
                        current_type: text(arguments, 3),
                        expected_types: texts(arguments, 4),
                        path: text(arguments, 5),
                        use_message_for_user: arguments.get(6).is_some_and(Value::is_truthy),
                    };
                    (
                        Error::new(Class::NotNormalizableValue(details), message()),
                        2,
                    )
                }
                "PartialDenormalizationException" => {
                    let data = arguments.first().cloned().unwrap_or(Value::Null);
                    let (errors, extra) = (errors(arguments, 1), errors(arguments, 2));
                    let error = Error::partial_denormalization(data, errors, &extra);
                    return Some(Self::value(error));
                }
                "UnexpectedPropertyException" => (Error::unexpected_property(&message()), 1),
                _ => return None,
            }
        };
        if previous == 2 {
            error.code = arguments.get(1).map_or(0, ops::to_int);
        }
        error.previous = arguments.get(previous).and_then(self::error).map(Box::new);
        Some(Self::value(error))
    }

    /// `NotNormalizableValueException::createForUnexpectedDataType(
    /// ...$arguments)`.
    #[must_use]
    pub fn create_for_unexpected_data_type(arguments: &[Value]) -> Value {
        let message = text(arguments, 0).unwrap_or_default();
        let data = arguments.get(1).unwrap_or(&Value::Null);
        let types = texts(arguments, 2).unwrap_or_default();
        let types: Vec<&str> = types.iter().map(String::as_str).collect();
        let (path, for_user) = (text(arguments, 3), arguments.get(4));
        let for_user = for_user.is_some_and(Value::is_truthy);
        let mut error =
            Error::for_unexpected_data_type(message, data, &types, path.as_deref(), for_user);
        error.code = arguments.get(5).map_or(0, ops::to_int);
        error.previous = arguments.get(6).and_then(self::error).map(Box::new);
        Self::value(error)
    }

    /// The names of the methods that only this exception has.
    const fn own_methods(&self) -> &'static [&'static str] {
        match &self.error.class {
            Class::ExtraAttributes { .. } => &["getExtraAttributes"],
            Class::MissingConstructorArguments { .. } => {
                &["getMissingConstructorArguments", "getClass"]
            }
            Class::NotNormalizableValue(_) => &[
                "getCurrentType",
                "getExpectedTypes",
                "getPath",
                "canUseMessageForUser",
            ],
            Class::PartialDenormalization(_) => &[
                "getData",
                "getErrors",
                "getNotNormalizableValueErrors",
                "getExtraAttributesError",
            ],
            _ => &[],
        }
    }

    /// The methods that only this exception has.
    fn own(&self, method: &str) -> Option<Value> {
        Some(match (&self.error.class, method) {
            (Class::ExtraAttributes { extra_attributes }, "getextraattributes") => {
                list(extra_attributes)
            }
            (
                Class::MissingConstructorArguments {
                    missing_arguments, ..
                },
                "getmissingconstructorarguments",
            ) => list(missing_arguments),
            (Class::MissingConstructorArguments { class, .. }, "getclass") => {
                optional(class.as_deref())
            }
            (Class::NotNormalizableValue(details), "getcurrenttype") => {
                optional(details.current_type.as_deref())
            }
            (Class::NotNormalizableValue(details), "getexpectedtypes") => {
                details.expected_types.as_deref().map_or(Value::Null, list)
            }
            (Class::NotNormalizableValue(details), "getpath") => optional(details.path.as_deref()),
            (Class::NotNormalizableValue(details), "canusemessageforuser") => {
                details.use_message_for_user.into()
            }
            (Class::PartialDenormalization(partial), "getdata") => partial.data.clone(),
            (
                Class::PartialDenormalization(partial),
                "geterrors" | "getnotnormalizablevalueerrors",
            ) => {
                let errors = partial.not_normalizable_errors.iter().cloned();
                PhpArray::list(errors.map(Self::value)).into()
            }
            (Class::PartialDenormalization(partial), "getextraattributeserror") => {
                let error = partial.extra_attributes_error.clone();
                error.map_or(Value::Null, Self::value)
            }
            _ => return None,
        })
    }
}

impl PhpObject for ErrorObject {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        if let Class::UnexpectedProperty { property } = &self.error.class {
            properties.insert("property", Value::from(property.as_str()));
        }
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        self.error.is_a(class)
    }

    fn methods(&self) -> Vec<String> {
        let methods = METHODS.iter().chain(self.own_methods());
        methods.map(|&method| method.to_owned()).collect()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Outcome> {
        let method = name.to_ascii_lowercase();
        Some(Ok(match method.as_str() {
            "getmessage" => self.error.message.as_str().into(),
            "getcode" => self.error.code.into(),
            "getprevious" => {
                let previous = self.error.previous.as_deref().cloned();
                previous.map_or(Value::Null, Self::value)
            }
            "getfile" => "".into(),
            "getline" => 0.into(),
            "gettrace" => PhpArray::new().into(),
            "gettraceasstring" => "#0 {main}".into(),
            method => self.own(method)?,
        }))
    }
}
