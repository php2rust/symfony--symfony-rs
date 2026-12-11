//! Port of Symfony\Component\Serializer\Normalizer\DataUriNormalizer.php:
//! a `\SplFileInfo` as a `data:` URI, and a `data:` URI back as a
//! `\SplFileObject` or an http-foundation `File`.
//!
//! PHP's `\SplFileInfo`/`\SplFileObject` and http-foundation's `File` are
//! read through their PHP methods (`getPathname()`, `openFile()`,
//! `rewind()`, `eof()`, `fgets()`, `getMimeType()`), and created with
//! the classes a port registers ([`php::register_class`]); the MIME type
//! guesser is any object with `guessMimeType()`. Without a guesser this
//! port has no `MimeTypes::getDefault()` (symfony/mime is not a
//! dependency of the serializer): `FrameworkBundle` passes its
//! `mime_types` service.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/DataUriNormalizer.php

use std::sync::LazyLock;

use base64::Engine as _;
use php_pcre::Pcre;
use php_value::{Key, PhpArray, PhpString, Thrown, Value};

use super::date_time_zone_normalizer::deserialization_path;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::{Context, Result, SerializerComponent, php};

/// `\SplFileInfo::class`.
const SPL_FILE_INFO: &str = "SplFileInfo";
/// `\SplFileObject::class`.
const SPL_FILE_OBJECT: &str = "SplFileObject";
/// `File::class`.
pub const FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\File";

/// `SUPPORTED_TYPES`.
const SUPPORTED_TYPES: [&str; 3] = [SPL_FILE_INFO, SPL_FILE_OBJECT, FILE];

/// The `data:` URI the denormalizer takes.
static DATA_URI: LazyLock<std::result::Result<Pcre, php_pcre::PcreError>> = LazyLock::new(|| {
    Pcre::new(
        br"/^data:([a-z0-9][a-z0-9\!\#\$\&\-\^\_\+\.]{0,126}\/[a-z0-9][a-z0-9\!\#\$\&\-\^\_\+\.]{0,126}(;[a-z0-9\-]+\=[a-z0-9\-]+)?)?(;base64)?,[a-z0-9\!\$\&\\\'\,\(\)\*\+\;\=\-\.\_\~\:\@\/\?\%\s]*\s*$/i",
    )
});

/// The media type of a `data:` path, for a guesser's `LogicException`.
static DATA_PATH: LazyLock<std::result::Result<Pcre, php_pcre::PcreError>> =
    LazyLock::new(|| Pcre::new(br"{^data:(?://)?([^,]*?)(?:;base64)?,}"));

/// `DataUriNormalizer`.
#[derive(Debug, Clone, Default)]
pub struct DataUriNormalizer {
    mime_type_guesser: Option<Value>,
}

impl DataUriNormalizer {
    /// `new DataUriNormalizer($mimeTypeGuesser)`.
    pub const fn new(mime_type_guesser: Option<Value>) -> Self {
        Self { mime_type_guesser }
    }

    /// `getMimeType($object)`.
    fn get_mime_type(&self, object: &Value) -> Result<String> {
        let guessed = if php::value_instance_of(object, FILE) {
            call(object, "getMimeType", &[])
        } else {
            match &self.mime_type_guesser {
                None => Ok(Value::Null),
                Some(guesser) => call(object, "getPathname", &[])
                    .and_then(|path| call(guesser, "guessMimeType", &[path])),
            }
        };
        match guessed {
            Ok(mime_type) => Ok(text(&mime_type)
                .filter(|m| !m.is_empty() && m != "0")
                .unwrap_or_else(|| "application/octet-stream".to_owned())),
            Err(thrown) if php::is_a(&thrown.class, "LogicException") => {
                let path = call(object, "getPathname", &[]).map_err(Error::php)?;
                let path = text(&path).unwrap_or_default();
                let groups = match &*DATA_PATH {
                    Ok(pcre) => pcre.captures_from(path.as_bytes(), 0).ok().flatten(),
                    Err(_) => None,
                };
                let media_type = groups.map(|groups| {
                    groups
                        .get(1)
                        .copied()
                        .flatten()
                        .and_then(|(start, end)| path.as_bytes().get(start..end))
                        .map_or_else(String::new, |m| String::from_utf8_lossy(m).into_owned())
                });
                match media_type {
                    None => Err(Error::php(thrown)),
                    Some(m) if m.is_empty() => Ok("text/plain".to_owned()),
                    Some(m) => Ok(m),
                }
            }
            Err(thrown) => Err(Error::php(thrown)),
        }
    }
}

/// `$object->$method(...$arguments)`.
fn call(object: &Value, method: &str, arguments: &[Value]) -> std::result::Result<Value, Thrown> {
    let Some(o) = object.as_object() else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                object.debug_type()
            ),
            0,
        ));
    };
    o.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", o.class()),
            0,
        ))
    })
}

/// A string value's text.
fn text(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

impl SupportedTypesInterface for DataUriNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        SUPPORTED_TYPES
            .iter()
            .map(|t| ((*t).to_owned(), Some(true)))
            .collect()
    }
}

impl NormalizerInterface for DataUriNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        if !php::value_instance_of(data, SPL_FILE_INFO) {
            return Err(Error::invalid_argument(
                "The object must be an instance of \"\\SplFileInfo\".",
            ));
        }

        let mime_type = self.get_mime_type(data)?;
        let file = if php::value_instance_of(data, SPL_FILE_OBJECT) {
            data.clone()
        } else {
            call(data, "openFile", &[]).map_err(Error::php)?
        };

        let mut file_data = Vec::new();
        call(&file, "rewind", &[]).map_err(Error::php)?;
        while !call(&file, "eof", &[]).map_err(Error::php)?.is_truthy() {
            let line = call(&file, "fgets", &[]).map_err(Error::php)?;
            if let Some(line) = line.to_php_string() {
                file_data.extend_from_slice(line.as_bytes());
            }
        }

        let uri = if mime_type.split('/').next() == Some("text") {
            format!(
                "data:{mime_type},{}",
                String::from_utf8_lossy(&php_value::url::rawurlencode(&file_data))
            )
        } else {
            format!(
                "data:{mime_type};base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&file_data)
            )
        };
        Ok(Value::String(PhpString::from(uri)))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::value_instance_of(data, SPL_FILE_INFO))
    }
}

fn is_supported(ty: &str) -> bool {
    SUPPORTED_TYPES.contains(&ty)
}

impl DenormalizerInterface for DataUriNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        if php::value_instance_of(&data, SPL_FILE_INFO) && php::value_instance_of(&data, ty) {
            return Ok(data);
        }

        if !is_supported(ty) && php::is_a(ty, SPL_FILE_INFO) {
            return Err(Error::for_unexpected_data_type(
                format!(
                    "Data expected to be an instance of \"{ty}\" (\"{}\" given).",
                    data.debug_type()
                ),
                &data,
                &[ty],
                deserialization_path(context).as_deref(),
                true,
            ));
        }

        let valid = match (&data, &*DATA_URI) {
            (Value::String(s), Ok(pcre)) => pcre.is_match(s.as_bytes()).unwrap_or(false),
            _ => false,
        };
        if !valid {
            return Err(Error::for_unexpected_data_type(
                "The provided \"data:\" URI is not valid.",
                &data,
                &["string"],
                deserialization_path(context).as_deref(),
                true,
            ));
        }

        // PHP opens a "data:" URI as a local path when its scheme is not lowercase
        let bytes = data.to_php_string().unwrap_or_default();
        let mut uri = b"data:".to_vec();
        uri.extend_from_slice(bytes.as_bytes().get(5..).unwrap_or_default());
        let uri = Value::String(PhpString::from(uri));

        let created = match ty {
            FILE => {
                let mut arguments = PhpArray::new();
                arguments.insert(Key::Int(0), uri.clone());
                arguments.insert(Key::Int(1), Value::Bool(false));
                Some(php::new_instance_args(FILE, &arguments))
            }
            SPL_FILE_OBJECT | SPL_FILE_INFO => {
                let mut arguments = PhpArray::new();
                arguments.insert(Key::Int(0), uri.clone());
                Some(php::new_instance_args(SPL_FILE_OBJECT, &arguments))
            }
            _ => None,
        };
        match created {
            Some(Ok(object)) => Ok(Value::Object(object)),
            Some(Err(thrown)) if php::is_a(&thrown.class, "RuntimeException") => {
                Err(Error::for_unexpected_data_type(
                    thrown.message.to_string_lossy(),
                    &uri,
                    &["string"],
                    deserialization_path(context).as_deref(),
                    false,
                )
                .with_previous(Error::php(thrown)))
            }
            Some(Err(thrown)) => Err(Error::php(thrown)),
            None => Err(Error::invalid_argument(format!(
                "The class parameter \"{ty}\" is not supported. It must be one of \"SplFileInfo\", \"SplFileObject\" or \"Symfony\\Component\\HttpFoundation\\File\\File\"."
            ))),
        }
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(is_supported(ty) || php::is_a(ty, SPL_FILE_INFO))
    }
}

impl SerializerComponent for DataUriNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\DataUriNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
