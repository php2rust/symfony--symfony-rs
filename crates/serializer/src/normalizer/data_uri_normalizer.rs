//! Port of Symfony\Component\Serializer\Normalizer\DataUriNormalizer.php:
//! a `\SplFileInfo` as a `data:` URI, and a `data:` URI back as a
//! `\SplFileObject` or an http-foundation `File`.
//!
//! PHP's `\SplFileInfo`/`\SplFileObject` and http-foundation's `File` are
//! read through their PHP methods (`getPathname()`, `openFile()`,
//! `rewind()`, `eof()`, `fgets()`, `getMimeType()`), so any object of
//! those classes is normalized. A `data:` URI is denormalized into the
//! `\SplFileObject` of `symfony_finder::spl_file`, or (feature
//! `http-foundation`) a `File` of symfony-http-foundation. The MIME type
//! guesser is any object with `guessMimeType()`; without one, the
//! feature `mime` gives `MimeTypes::getDefault()` of symfony-mime, as
//! upstream does when that component is installed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/DataUriNormalizer.php

use std::sync::LazyLock;

use base64::Engine as _;
use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};
use symfony_finder::spl_file;

use super::date_time_zone_normalizer::deserialization_path;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::{Context, Result, SerializerComponent, php};

/// `File::class` and `UploadedFile::class` in the class table, as
/// subclasses of `\SplFileInfo`, once (`class_exists(File::class)`).
#[cfg(feature = "http-foundation")]
pub(crate) fn declare_file_classes() {
    use php2rs_compatibility_tools::value::reflection::ClassInfo;
    use symfony_type_info::class_table;

    static DECLARED: std::sync::Once = std::sync::Once::new();
    DECLARED.call_once(|| {
        if !class_table::class_exists(FILE) {
            let mut file = ClassInfo::new(FILE).implements("Stringable");
            file.parents = vec![SPL_FILE_INFO.to_owned()];
            class_table::declare_class(file);
        }
        if !class_table::class_exists(UPLOADED_FILE) {
            let mut uploaded = ClassInfo::new(UPLOADED_FILE).implements("Stringable");
            uploaded.parents = vec![FILE.to_owned(), SPL_FILE_INFO.to_owned()];
            class_table::declare_class(uploaded);
        }
        #[cfg(feature = "http-kernel")]
        crate::http_kernel::declare_reference_class();
    });
}

#[cfg(not(feature = "http-foundation"))]
pub(crate) const fn declare_file_classes() {}

/// `UploadedFile::class`.
#[cfg(feature = "http-foundation")]
pub(crate) const UPLOADED_FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\UploadedFile";

/// Whether an exception of `class` is a `\LogicException`: symfony/mime's
/// `InvalidArgumentException` and `LogicException` are.
fn is_logic_exception(class: &str) -> bool {
    php::is_a(class, "LogicException")
        || [
            "Symfony\\Component\\Mime\\Exception\\InvalidArgumentException",
            "Symfony\\Component\\Mime\\Exception\\LogicException",
            "InvalidArgumentException",
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
}

/// `\SplFileInfo::class`.
const SPL_FILE_INFO: &str = "SplFileInfo";
/// `\SplFileObject::class`.
const SPL_FILE_OBJECT: &str = "SplFileObject";
/// `File::class`.
pub const FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\File";

/// `SUPPORTED_TYPES`.
const SUPPORTED_TYPES: [&str; 3] = [SPL_FILE_INFO, SPL_FILE_OBJECT, FILE];

/// The `data:` URI the denormalizer takes.
static DATA_URI: LazyLock<std::result::Result<Pcre, php2rs_compatibility_tools::regex::PcreError>> =
    LazyLock::new(|| {
        Pcre::new(
        br"/^data:([a-z0-9][a-z0-9\!\#\$\&\-\^\_\+\.]{0,126}\/[a-z0-9][a-z0-9\!\#\$\&\-\^\_\+\.]{0,126}(;[a-z0-9\-]+\=[a-z0-9\-]+)?)?(;base64)?,[a-z0-9\!\$\&\\\'\,\(\)\*\+\;\=\-\.\_\~\:\@\/\?\%\s]*\s*$/i",
    )
    });

/// The media type of a `data:` path, for a guesser's `LogicException`.
static DATA_PATH: LazyLock<
    std::result::Result<Pcre, php2rs_compatibility_tools::regex::PcreError>,
> = LazyLock::new(|| Pcre::new(br"{^data:(?://)?([^,]*?)(?:;base64)?,}"));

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
                None => default_guess(object),
                Some(guesser) => call(object, "getPathname", &[])
                    .and_then(|path| call(guesser, "guessMimeType", &[path])),
            }
        };
        match guessed {
            Ok(mime_type) => Ok(text(&mime_type)
                .filter(|m| !m.is_empty() && m != "0")
                .unwrap_or_else(|| "application/octet-stream".to_owned())),
            Err(thrown) if is_logic_exception(&thrown.class) => {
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

/// `MimeTypes::getDefault()->guessMimeType($object->getPathname())`.
#[cfg(feature = "mime")]
fn default_guess(object: &Value) -> std::result::Result<Value, Thrown> {
    use symfony_mime::{MimeTypeGuesser as _, MimeTypes};

    let path = call(object, "getPathname", &[])?;
    let path = path.to_php_string().unwrap_or_default();
    match MimeTypes::get_default().guess_mime_type(path.as_bytes()) {
        Ok(guessed) => Ok(guessed.map_or(Value::Null, |m| Value::from(m.as_str()))),
        Err(error) => Err(Thrown::new(error.class().name(), error.message(), 0)),
    }
}

/// No guesser: `null`.
#[cfg(not(feature = "mime"))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as with the feature mime"
)]
fn default_guess(_object: &Value) -> std::result::Result<Value, Thrown> {
    Ok(Value::Null)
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

/// Writes the literal plus signs of a `data:` URI without Base64 as `%2B`.
fn escape_plus_signs(uri: Vec<u8>) -> Vec<u8> {
    let Some(comma) = uri.iter().position(|byte| *byte == b',') else {
        return uri;
    };
    let (head, payload) = uri.split_at(comma);
    let is_base64 = head
        .last_chunk::<7>()
        .is_some_and(|end| end.eq_ignore_ascii_case(b";base64"));
    if is_base64 {
        return uri;
    }
    let mut escaped = head.to_vec();
    for byte in payload {
        match byte {
            b'+' => escaped.extend_from_slice(b"%2B"),
            other => escaped.push(*other),
        }
    }
    escaped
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
        let at_end =
            || -> Result<bool> { Ok(call(&file, "eof", &[]).map_err(Error::php)?.is_truthy()) };
        if call(&file, "fseek", &[Value::Int(0)]).map_err(Error::php)? != Value::Int(0) {
            return Err(Error::not_normalizable("Unable to rewind the file."));
        }
        while !at_end()? {
            let chunk = call(&file, "fread", &[Value::Int(16372)]).map_err(Error::php)?;
            match &chunk {
                Value::String(chunk) if !chunk.as_bytes().is_empty() || at_end()? => {
                    file_data.extend_from_slice(chunk.as_bytes());
                }
                _ => {
                    return Err(Error::not_normalizable("Unable to read the file."));
                }
            }
        }

        let uri = if mime_type.split('/').next() == Some("text") {
            format!(
                "data:{mime_type},{}",
                String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(
                    &file_data
                ))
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
        declare_file_classes();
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

        let mut data = data;
        if let Value::String(text) = &data
            && let Some((start, rest)) = text.as_bytes().split_at_checked(14)
            && start.eq_ignore_ascii_case(b"data:;charset=")
        {
            let parameter = start.get(5..).unwrap_or_default();
            data = Value::String(PhpString::from(
                [b"data:text/plain", parameter, rest].concat(),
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
        // PHP's data stream wrapper decodes literal plus signs as spaces outside Base64.
        uri = escape_plus_signs(uri);
        let uri = PhpString::from(uri);

        let created = match ty {
            FILE => Some(new_file(uri.as_bytes())),
            SPL_FILE_OBJECT | SPL_FILE_INFO => {
                Some(spl_file::FileObject::new(uri.as_bytes()).map(Value::new_object))
            }
            _ => None,
        };
        match created {
            Some(Ok(object)) => Ok(object),
            Some(Err(thrown)) if php::is_a(&thrown.class, "RuntimeException") => {
                Err(Error::for_unexpected_data_type(
                    thrown.message.to_string_lossy(),
                    &Value::String(uri),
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
        declare_file_classes();
        Ok(is_supported(ty) || php::is_a(ty, SPL_FILE_INFO))
    }
}

/// `new File($data, false)`, after the trailing `/` of the data (which
/// `\SplFileInfo` drops) are moved into an encoded payload.
#[cfg(feature = "http-foundation")]
fn new_file(uri: &[u8]) -> std::result::Result<Value, Thrown> {
    use symfony_http_foundation::file::File;

    let mut data = uri.to_vec();
    // \SplFileInfo trims trailing slashes, but they are part of the data
    if data.ends_with(b"/")
        && let Some(content) = spl_file::file_get_contents(&data)
    {
        let comma = data.iter().position(|&c| c == b',').unwrap_or(data.len());
        let mut media_type = data[..comma].to_vec();
        if media_type.len() >= 7
            && media_type[media_type.len() - 7..].eq_ignore_ascii_case(b";base64")
        {
            media_type.truncate(media_type.len() - 7);
        }
        media_type.push(b',');
        media_type.extend_from_slice(&php2rs_compatibility_tools::value::url::rawurlencode(
            &content,
        ));
        data = media_type;
    }
    File::new(data, false)
        .map(Value::new_object)
        .map_err(|e| Thrown::new(e.class().name(), e.message().clone(), 0))
}

/// `File::class` without symfony/http-foundation.
#[cfg(not(feature = "http-foundation"))]
fn new_file(_uri: &[u8]) -> std::result::Result<Value, Thrown> {
    Err(Thrown::new(
        "Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException",
        format!(
            "Cannot denormalize to a \"{FILE}\" without the HttpFoundation component installed. Try running \"composer require symfony/http-foundation\"."
        ),
        0,
    ))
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
