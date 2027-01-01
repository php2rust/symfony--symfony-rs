//! `MimeTypes` as a container service: the `mime_types` service of
//! `FrameworkBundle` (`new MimeTypes()`, then `setDefault($this)` and a
//! `registerGuesser()` call per `mime.mime_type_guesser` service).
//!
//! A guesser service is a [`MimeTypesObject`] or any other object that
//! is a `MimeTypeGuesserInterface`, whose methods `isGuesserSupported()`
//! and `guessMimeType($path)` are called by name (a container's
//! `ServiceObject` included). An exception such a guesser throws is not one of this
//! component's classes: it is refused as `NotPorted`, with its class and
//! message.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_dependency_injection::service_object::call_method;

use crate::exception::{Class, Error, Result};
use crate::mime_types::{MimeTypeGuesser, MimeTypes};

/// `Symfony\Component\Mime\MimeTypes`.
pub const MIME_TYPES: &str = "Symfony\\Component\\Mime\\MimeTypes";

/// `Symfony\Component\Mime\MimeTypeGuesserInterface`.
const MIME_TYPE_GUESSER_INTERFACE: &str = "Symfony\\Component\\Mime\\MimeTypeGuesserInterface";

/// The classes and interfaces a `MimeTypes` is an instance of.
const MIME_TYPES_TYPES: &[&str] = &[
    MIME_TYPES,
    "Symfony\\Component\\Mime\\MimeTypesInterface",
    MIME_TYPE_GUESSER_INTERFACE,
];

/// A shared [`MimeTypes`] as a PHP object.
#[derive(Debug, Clone)]
pub struct MimeTypesObject(pub Arc<MimeTypes>);

impl MimeTypesObject {
    /// The `MimeTypes` a value holds, if it holds a `MimeTypesObject`.
    pub fn of(value: &Value) -> Option<Arc<MimeTypes>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(object.0.clone())
    }
}

/// A guesser service of another class, asked through its methods.
#[derive(Debug)]
struct ObjectGuesser(Value);

/// An exception the guesser threw, which is not one of this component's.
fn thrown_error(error: &symfony_dependency_injection::Error) -> Error {
    Error::new(
        Class::NotPorted,
        format!("{}: {}", error.class(), error.message()),
    )
}

impl MimeTypeGuesser for ObjectGuesser {
    fn is_guesser_supported(&self) -> bool {
        call_method(&self.0, "isGuesserSupported", &[]).is_ok_and(|value| value.is_truthy())
    }

    fn guess_mime_type(&self, path: &[u8]) -> Result<Option<String>> {
        match call_method(
            &self.0,
            "guessMimeType",
            &[Value::from(
                php2rs_compatibility_tools::value::PhpString::from(path),
            )],
        ) {
            Ok(Value::Null) => Ok(None),
            Ok(value) => Ok(value
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned())),
            Err(error) => Err(thrown_error(&error)),
        }
    }
}

/// The guesser a container value is: a `MimeTypes`, or another
/// `MimeTypeGuesserInterface` object.
pub fn guesser_of(value: &Value) -> Option<Arc<dyn MimeTypeGuesser>> {
    if let Some(mime_types) = MimeTypesObject::of(value) {
        return Some(mime_types);
    }
    value
        .as_object()?
        .instance_of(MIME_TYPE_GUESSER_INTERFACE)
        .then(|| Arc::new(ObjectGuesser(value.clone())) as Arc<dyn MimeTypeGuesser>)
}

fn string_list(values: Vec<String>) -> Value {
    Value::Array(PhpArray::list(values.into_iter().map(Value::from)))
}

impl PhpObject for MimeTypesObject {
    fn class(&self) -> &str {
        MIME_TYPES
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        MIME_TYPES_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "setDefault",
            "getDefault",
            "registerGuesser",
            "getExtensions",
            "getMimeTypes",
            "isGuesserSupported",
            "guessMimeType",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        let first = arguments.first().cloned().unwrap_or_default();
        let string = || {
            first
                .to_php_string()
                .map_or_default(|s| s.to_string_lossy().into_owned())
        };
        let type_error = |method: &str, expected: &str| {
            php2rs_compatibility_tools::value::value::Thrown::new(
                "TypeError",
                format!(
                    "{MIME_TYPES}::{method}(): Argument #1 must be of type {expected}, {} given",
                    first.debug_type()
                ),
                0,
            )
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "setdefault" => match Self::of(&first) {
                Some(default) => {
                    MimeTypes::set_default(default);
                    Ok(Value::Null)
                }
                None => Err(type_error("setDefault", MIME_TYPES)),
            },
            "getdefault" => Ok(default()),
            "registerguesser" => match guesser_of(&first) {
                Some(guesser) => {
                    self.0.register_guesser(guesser);
                    Ok(Value::Null)
                }
                None => Err(type_error(
                    "registerGuesser",
                    "Symfony\\Component\\Mime\\MimeTypeGuesserInterface",
                )),
            },
            "getextensions" => Ok(string_list(self.0.get_extensions(&string()))),
            "getmimetypes" => Ok(string_list(self.0.get_mime_types(&string()))),
            "isguessersupported" => Ok(Value::Bool(self.0.is_guesser_supported())),
            "guessmimetype" => match self.0.guess_mime_type(string().as_bytes()) {
                Ok(guess) => Ok(guess.map_or(Value::Null, Value::from)),
                Err(e) => Err(php2rs_compatibility_tools::value::value::Thrown::new(
                    e.class_name(),
                    e.message().to_owned(),
                    0,
                )),
            },
            _ => return None,
        })
    }
}

/// `MimeTypes::getDefault()`, which can also make a service.
pub fn default() -> Value {
    Value::new_object(MimeTypesObject(MimeTypes::get_default()))
}

/// `new MimeTypes(array $map = [])`.
///
/// # Errors
///
/// A map that is not an array of lists of strings.
pub fn construct(arguments: &PhpArray) -> symfony_dependency_injection::Result<Value> {
    let map = arguments
        .get(&php2rs_compatibility_tools::value::Key::Int(0))
        .or_else(|| arguments.get(&php2rs_compatibility_tools::value::Key::from("map")))
        .cloned()
        .unwrap_or_default();
    let mut rows: Vec<(String, Vec<String>)> = Vec::new();
    match &map {
        Value::Null => {}
        Value::Array(map) => {
            for (mime_type, extensions) in map.iter() {
                let Value::Array(extensions) = extensions else {
                    return Err(symfony_dependency_injection::Error::invalid_argument(
                        "A MimeTypes map lists the extensions of each MIME type.",
                    ));
                };
                rows.push((
                    String::from_utf8_lossy(&mime_type.bytes()).into_owned(),
                    extensions
                        .values()
                        .filter_map(Value::to_php_string)
                        .map(|e| e.to_string_lossy().into_owned())
                        .collect(),
                ));
            }
        }
        other => {
            return Err(symfony_dependency_injection::Error::invalid_argument(
                format!(
                    "{MIME_TYPES}::__construct(): Argument #1 ($map) must be of type array, {} given",
                    other.debug_type()
                ),
            ));
        }
    }
    Ok(Value::new_object(MimeTypesObject(Arc::new(
        MimeTypes::new(rows),
    ))))
}
