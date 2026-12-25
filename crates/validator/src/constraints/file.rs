//! Port of Symfony\Component\Validator\Constraints\File.php and
//! FileValidator.php: a file (a path, an http-foundation `File` or an
//! `UploadedFile`) that exists, is readable, not empty, not too large, of
//! an allowed extension and MIME type, with a valid file name.
//!
//! Values are read as PHP does: an object that is an http-foundation
//! `File` is asked its `getPathname()` and `getMimeType()` by name (so a
//! subclass or a mock answers for itself), an `UploadedFile` also its
//! `isValid()`, `getError()` and `getClientOriginalName()`. Paths that are
//! not a `File` get their MIME type from symfony/mime's default
//! `MimeTypes`. `UploadedFile::getMaxFilesize()` is the one of PHP's
//! default ini settings (http-foundation has no ini).
//!
//! `mb_check_encoding()` and `mb_strlen()` of the file name know the
//! charsets of [`super::length`]; another name counts as an encoding
//! mbstring does not know (the charset violation).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/File.php Constraints/FileValidator.php

use std::path::Path;

use php_value::numeric::{Number, float_to_string};
use php_value::{PhpArray, PhpObject, PhpString, Value, path};
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_mime::{MimeTypeGuesser, MimeTypes};
use symfony_stopwatch::php::round;
use symfony_string::intl;

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{
    ConstraintValidatorInterface, Format, client_original_name, format_value, format_values,
};
use crate::constraints::length::Charset;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// http-foundation's `File` class.
const FILE_OBJECT: &str = "Symfony\\Component\\HttpFoundation\\File\\File";

/// http-foundation's `UploadedFile` class.
const UPLOADED_FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\UploadedFile";

/// PHP's `UPLOAD_ERR_*` constants.
const UPLOAD_ERR_INI_SIZE: i64 = 1;
const UPLOAD_ERR_FORM_SIZE: i64 = 2;
const UPLOAD_ERR_PARTIAL: i64 = 3;
const UPLOAD_ERR_NO_FILE: i64 = 4;
const UPLOAD_ERR_NO_TMP_DIR: i64 = 6;
const UPLOAD_ERR_CANT_WRITE: i64 = 7;
const UPLOAD_ERR_EXTENSION: i64 = 8;

/// The `filenameCountUnit` option: `File::FILENAME_COUNT_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilenameCountUnit {
    #[default]
    Bytes,
    Codepoints,
    Graphemes,
}

impl FilenameCountUnit {
    /// The constant's value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bytes => File::FILENAME_COUNT_BYTES,
            Self::Codepoints => File::FILENAME_COUNT_CODEPOINTS,
            Self::Graphemes => File::FILENAME_COUNT_GRAPHEMES,
        }
    }

    /// The unit a `filenameCountUnit` string names, or upstream's
    /// `InvalidArgumentException`.
    pub fn from_name(name: &str) -> Result<Self, Error> {
        match name {
            File::FILENAME_COUNT_BYTES => Ok(Self::Bytes),
            File::FILENAME_COUNT_CODEPOINTS => Ok(Self::Codepoints),
            File::FILENAME_COUNT_GRAPHEMES => Ok(Self::Graphemes),
            other => Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "The \"filenameCountUnit\" option must be one of the \"{}::FILENAME_COUNT_*\" constants (\"{other}\" given).",
                    File::CLASS
                ),
            )),
        }
    }
}

/// The named arguments of `new File(...)`.
#[derive(Debug, Clone, Default)]
pub struct FileOptions {
    /// `int|string|null $maxSize`.
    pub max_size: Option<Value>,
    pub binary_format: Option<bool>,
    /// `array|string|null $mimeTypes`.
    pub mime_types: Option<Value>,
    pub filename_max_length: Option<i64>,
    pub not_found_message: Option<String>,
    pub not_readable_message: Option<String>,
    pub max_size_message: Option<String>,
    pub mime_types_message: Option<String>,
    pub disallow_empty_message: Option<String>,
    pub filename_too_long_message: Option<String>,
    pub upload_ini_size_error_message: Option<String>,
    pub upload_form_size_error_message: Option<String>,
    pub upload_partial_error_message: Option<String>,
    pub upload_no_file_error_message: Option<String>,
    pub upload_no_tmp_dir_error_message: Option<String>,
    pub upload_cant_write_error_message: Option<String>,
    pub upload_extension_error_message: Option<String>,
    pub upload_error_message: Option<String>,
    /// `array|string|null $extensions`: extensions, or extensions
    /// mapped to their MIME types.
    pub extensions: Option<Value>,
    pub extensions_message: Option<String>,
    pub filename_charset: Option<String>,
    /// `?string $filenameCountUnit`, checked by the constructor.
    pub filename_count_unit: Option<String>,
    pub filename_charset_message: Option<String>,
    pub common: Common,
}

/// `File`.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub base: ConstraintBase,
    pub binary_format: Option<bool>,
    pub mime_types: Value,
    pub filename_max_length: Option<i64>,
    pub extensions: Value,
    pub filename_charset: Option<String>,
    pub filename_count_unit: FilenameCountUnit,
    pub not_found_message: String,
    pub not_readable_message: String,
    pub max_size_message: String,
    pub mime_types_message: String,
    pub extensions_message: String,
    pub disallow_empty_message: String,
    pub filename_too_long_message: String,
    pub filename_charset_message: String,
    pub upload_ini_size_error_message: String,
    pub upload_form_size_error_message: String,
    pub upload_partial_error_message: String,
    pub upload_no_file_error_message: String,
    pub upload_no_tmp_dir_error_message: String,
    pub upload_cant_write_error_message: String,
    pub upload_extension_error_message: String,
    pub upload_error_message: String,
    max_size: Option<Number>,
}

impl File {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\File";
    pub const NOT_FOUND_ERROR: &'static str = "d2a3fb6e-7ddc-4210-8fbf-2ab345ce1998";
    pub const NOT_READABLE_ERROR: &'static str = "c20c92a4-5bfa-4202-9477-28e800e0f6ff";
    pub const EMPTY_ERROR: &'static str = "5d743385-9775-4aa5-8ff5-495fb1e60137";
    pub const TOO_LARGE_ERROR: &'static str = "df8637af-d466-48c6-a59d-e7126250a654";
    pub const INVALID_MIME_TYPE_ERROR: &'static str = "744f00bc-4389-4c74-92de-9a43cde55534";
    pub const INVALID_EXTENSION_ERROR: &'static str = "c8c7315c-6186-4719-8b71-5659e16bdcb7";
    pub const FILENAME_TOO_LONG: &'static str = "e5706483-91a8-49d8-9a59-5e81a3c634a8";
    pub const FILENAME_INVALID_CHARACTERS: &'static str = "04ee58e1-42b4-45c7-8423-8a4a145fedd9";
    pub const FILENAME_COUNT_BYTES: &'static str = "bytes";
    pub const FILENAME_COUNT_CODEPOINTS: &'static str = "codepoints";
    pub const FILENAME_COUNT_GRAPHEMES: &'static str = "graphemes";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::NOT_FOUND_ERROR, "NOT_FOUND_ERROR"),
        (Self::NOT_READABLE_ERROR, "NOT_READABLE_ERROR"),
        (Self::EMPTY_ERROR, "EMPTY_ERROR"),
        (Self::TOO_LARGE_ERROR, "TOO_LARGE_ERROR"),
        (Self::INVALID_MIME_TYPE_ERROR, "INVALID_MIME_TYPE_ERROR"),
        (Self::INVALID_EXTENSION_ERROR, "INVALID_EXTENSION_ERROR"),
        (Self::FILENAME_TOO_LONG, "FILENAME_TOO_LONG"),
        (
            Self::FILENAME_INVALID_CHARACTERS,
            "FILENAME_INVALID_CHARACTERS",
        ),
    ];

    /// `new File(...)`.
    pub fn new(options: FileOptions) -> Result<Self, Error> {
        let msg =
            |value: Option<String>, default: &str| value.unwrap_or_else(|| default.to_owned());
        let mut constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            binary_format: options.binary_format,
            mime_types: options
                .mime_types
                .unwrap_or_else(|| Value::Array(PhpArray::new())),
            filename_max_length: options.filename_max_length,
            extensions: options
                .extensions
                .unwrap_or_else(|| Value::Array(PhpArray::new())),
            filename_charset: options.filename_charset,
            filename_count_unit: FilenameCountUnit::Bytes,
            not_found_message: msg(options.not_found_message, "The file could not be found."),
            not_readable_message: msg(options.not_readable_message, "The file is not readable."),
            max_size_message: msg(
                options.max_size_message,
                "The file is too large ({{ size }} {{ suffix }}). Allowed maximum size is {{ limit }} {{ suffix }}.",
            ),
            mime_types_message: msg(
                options.mime_types_message,
                "The mime type of the file is invalid ({{ type }}). Allowed mime types are {{ types }}.",
            ),
            extensions_message: msg(
                options.extensions_message,
                "The extension of the file is invalid ({{ extension }}). Allowed extensions are {{ extensions }}.",
            ),
            disallow_empty_message: msg(
                options.disallow_empty_message,
                "An empty file is not allowed.",
            ),
            filename_too_long_message: msg(
                options.filename_too_long_message,
                "The filename is too long. It should have {{ filename_max_length }} character or less.|The filename is too long. It should have {{ filename_max_length }} characters or less.",
            ),
            filename_charset_message: msg(
                options.filename_charset_message,
                "This filename does not match the expected charset.",
            ),
            upload_ini_size_error_message: msg(
                options.upload_ini_size_error_message,
                "The file is too large. Allowed maximum size is {{ limit }} {{ suffix }}.",
            ),
            upload_form_size_error_message: msg(
                options.upload_form_size_error_message,
                "The file is too large.",
            ),
            upload_partial_error_message: msg(
                options.upload_partial_error_message,
                "The file was only partially uploaded.",
            ),
            upload_no_file_error_message: msg(
                options.upload_no_file_error_message,
                "No file was uploaded.",
            ),
            upload_no_tmp_dir_error_message: msg(
                options.upload_no_tmp_dir_error_message,
                "No temporary folder was configured in php.ini.",
            ),
            upload_cant_write_error_message: msg(
                options.upload_cant_write_error_message,
                "Cannot write temporary file to disk.",
            ),
            upload_extension_error_message: msg(
                options.upload_extension_error_message,
                "A PHP extension caused the upload to fail.",
            ),
            upload_error_message: msg(
                options.upload_error_message,
                "The file could not be uploaded.",
            ),
            max_size: None,
        };

        if let Some(max_size) = options.max_size.filter(|v| !v.is_null()) {
            constraint.normalize_binary_format(&max_size)?;
        }

        if let Some(unit) = options.filename_count_unit {
            constraint.filename_count_unit = FilenameCountUnit::from_name(&unit)?;
        }

        Ok(constraint)
    }

    /// `$constraint->maxSize`: bytes (a float past `PHP_INT_MAX`).
    pub const fn max_size(&self) -> Option<Number> {
        self.max_size
    }

    /// `$constraint->maxSize = $value` (`__set('maxSize', ...)`): the size
    /// in bytes; the binary format follows it unless set. An invalid size
    /// is upstream's `ConstraintDefinitionException`, and nothing changes.
    pub fn set_max_size(&mut self, value: &Value) -> Result<(), Error> {
        self.normalize_binary_format(value)
    }

    /// `__isset($option)`: `maxSize`, and the `groups` of `Constraint`.
    #[expect(
        clippy::unused_self,
        reason = "PHP's `__isset()` is an instance method"
    )]
    pub fn isset(&self, option: &str) -> bool {
        option == "maxSize" || option == "groups"
    }

    /// `normalizeBinaryFormat($maxSize)`.
    fn normalize_binary_format(&mut self, max_size: &Value) -> Result<(), Error> {
        let text = max_size.to_php_string().unwrap_or_default();
        let bytes = text.as_bytes();
        let invalid = || {
            Error::new(
                Class::ConstraintDefinition,
                format!(
                    "\"{}\" is not a valid maximum size.",
                    String::from_utf8_lossy(bytes)
                ),
            )
        };

        // ctype_digit((string) $maxSize)
        if !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit) {
            self.max_size = Some(digits(bytes));
            self.binary_format.get_or_insert(false);
            return Ok(());
        }

        // preg_match('/^(\d++)(k|ki|m|mi|g|gi)$/i', $maxSize)
        let split = bytes
            .iter()
            .position(|b| !b.is_ascii_digit())
            .unwrap_or(bytes.len());
        let (number, unit) = bytes.split_at(split);
        let unit = unit.to_ascii_lowercase();
        let factor: i64 = match unit.as_slice() {
            b"k" => 1000,
            b"ki" => 1 << 10,
            b"m" => 1000 * 1000,
            b"mi" => 1 << 20,
            b"g" => 1000 * 1000 * 1000,
            b"gi" => 1 << 30,
            _ => return Err(invalid()),
        };
        if number.is_empty() {
            return Err(invalid());
        }
        self.max_size = Some(multiply(digits(number), factor));
        self.binary_format.get_or_insert(unit.len() == 2);
        Ok(())
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert(
            "binaryFormat",
            self.binary_format.map_or(Value::Null, Value::Bool),
        );
        properties.insert("mimeTypes", self.mime_types.clone());
        properties.insert(
            "filenameMaxLength",
            self.filename_max_length.map_or(Value::Null, Value::Int),
        );
        properties.insert("extensions", self.extensions.clone());
        properties.insert(
            "filenameCharset",
            self.filename_charset
                .as_deref()
                .map_or(Value::Null, Value::from),
        );
        properties.insert(
            "filenameCountUnit",
            Value::from(self.filename_count_unit.as_str()),
        );
        for (name, message) in [
            ("notFoundMessage", &self.not_found_message),
            ("notReadableMessage", &self.not_readable_message),
            ("maxSizeMessage", &self.max_size_message),
            ("mimeTypesMessage", &self.mime_types_message),
            ("extensionsMessage", &self.extensions_message),
            ("disallowEmptyMessage", &self.disallow_empty_message),
            ("filenameTooLongMessage", &self.filename_too_long_message),
            ("filenameCharsetMessage", &self.filename_charset_message),
            (
                "uploadIniSizeErrorMessage",
                &self.upload_ini_size_error_message,
            ),
            (
                "uploadFormSizeErrorMessage",
                &self.upload_form_size_error_message,
            ),
            (
                "uploadPartialErrorMessage",
                &self.upload_partial_error_message,
            ),
            (
                "uploadNoFileErrorMessage",
                &self.upload_no_file_error_message,
            ),
            (
                "uploadNoTmpDirErrorMessage",
                &self.upload_no_tmp_dir_error_message,
            ),
            (
                "uploadCantWriteErrorMessage",
                &self.upload_cant_write_error_message,
            ),
            (
                "uploadExtensionErrorMessage",
                &self.upload_extension_error_message,
            ),
            ("uploadErrorMessage", &self.upload_error_message),
        ] {
            properties.insert(name, Value::from(message.as_str()));
        }
        properties.insert("maxSize", number_value(self.max_size));
        properties
    }
}

/// A run of ASCII digits as PHP reads it: an int, or a float past
/// `PHP_INT_MAX`.
fn digits(bytes: &[u8]) -> Number {
    let text = String::from_utf8_lossy(bytes);
    text.parse::<i64>().map_or_else(
        |_| Number::Float(text.parse().unwrap_or(f64::INFINITY)),
        Number::Int,
    )
}

/// `$number * $factor`, a float when the product passes `PHP_INT_MAX`.
#[expect(clippy::cast_precision_loss, reason = "PHP's int to float overflow")]
fn multiply(number: Number, factor: i64) -> Number {
    match number {
        Number::Int(n) => n
            .checked_mul(factor)
            .map_or_else(|| Number::Float(n as f64 * factor as f64), Number::Int),
        Number::Float(f) => Number::Float(f * factor as f64),
    }
}

fn number_value(number: Option<Number>) -> Value {
    match number {
        Some(Number::Int(n)) => Value::Int(n),
        Some(Number::Float(f)) => Value::Float(f),
        None => Value::Null,
    }
}

#[expect(clippy::cast_precision_loss, reason = "PHP's int to float comparison")]
const fn as_f64(number: Number) -> f64 {
    match number {
        Number::Int(n) => n as f64,
        Number::Float(f) => f,
    }
}

/// `$number` is truthy.
fn truthy(number: Option<Number>) -> bool {
    number.is_some_and(|n| as_f64(n) != 0.0)
}

impl ClassName for File {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(File {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `FileValidator::KB_BYTES` and the other factors.
pub const KB_BYTES: i64 = 1000;
pub const MB_BYTES: i64 = 1_000_000;
pub const KIB_BYTES: i64 = 1024;
pub const MIB_BYTES: i64 = 1_048_576;

/// `SUFFICES[$coef]`; PHP's undefined key gives `null` (`''` here).
#[expect(clippy::float_cmp, reason = "PHP's float keys are exact integers here")]
fn suffix(coef: f64) -> &'static str {
    [
        (1.0, "bytes"),
        (1000.0, "kB"),
        (1_000_000.0, "MB"),
        (1024.0, "KiB"),
        (1_048_576.0, "MiB"),
    ]
    .iter()
    .find(|(c, _)| *c == coef)
    .map_or("", |(_, s)| s)
}

/// `(string) ($limit / $coef)`: PHP's `/` of two ints that divide is an
/// int; anything else is a float, written with `precision = 14`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the coefficient is checked to be an exact integer"
)]
fn divided(limit: Number, coef: f64) -> String {
    if let Number::Int(limit) = limit
        && coef.fract() == 0.0
        && coef >= 1.0
        && limit % (coef as i64) == 0
    {
        return (limit / coef as i64).to_string();
    }
    float_to_string(as_f64(limit) / coef)
}

/// `moreDecimalsThan($double, $numberOfDecimals)`.
fn more_decimals_than(double: &str, number_of_decimals: usize) -> bool {
    let value: f64 = double.parse().unwrap_or(0.0);
    double.len() > float_to_string(round(value, number_of_decimals)).len()
}

/// `factorizeSizes($size, $limit, $binaryFormat)`: the size and the limit
/// in the largest unit that shows the limit with at most two decimals,
/// and the unit.
#[expect(clippy::cast_precision_loss, reason = "PHP's int to float division")]
pub fn factorize_sizes(
    size: i64,
    limit: Number,
    binary_format: bool,
) -> (String, String, &'static str) {
    let (mut coef, coef_factor) = if binary_format {
        (MIB_BYTES as f64, KIB_BYTES as f64)
    } else {
        (MB_BYTES as f64, KB_BYTES as f64)
    };

    // If $limit < $coef, $limitAsString could be < 1 with less than 3 decimals.
    // In this case, we would end up displaying an allowed size < 1 (eg: 0.1 MB).
    // It looks better to keep on factorizing (to display 100 kB for example).
    #[expect(clippy::while_float, reason = "upstream's loop on float coefficients")]
    while as_f64(limit) < coef {
        coef /= coef_factor;
    }

    let mut limit_as_string = divided(limit, coef);

    // Restrict the limit to 2 decimals (without rounding! we
    // need the precise value)
    while more_decimals_than(&limit_as_string, 2) {
        coef /= coef_factor;
        limit_as_string = divided(limit, coef);
    }

    // Convert size to the same measure, but round to 2 decimals
    let mut size_as_string = float_to_string(round(size as f64 / coef, 2));

    // If the size and limit produce the same string output
    // (due to rounding), reduce the coefficient
    while size_as_string == limit_as_string {
        coef /= coef_factor;
        limit_as_string = divided(limit, coef);
        size_as_string = float_to_string(round(size as f64 / coef, 2));
    }

    (size_as_string, limit_as_string, suffix(coef))
}

/// What a method of a file object returned, or the error it threw.
fn call(object: &dyn PhpObject, method: &str) -> Result<Value, Error> {
    match object.call_method(method, &[]) {
        Some(Ok(value)) => Ok(value),
        Some(Err(thrown)) => Err(Error::php(thrown)),
        None => Err(Error::new(
            Class::Logic,
            format!("Call to undefined method {}::{method}()", object.class()),
        )),
    }
}

fn string(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// `FileValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct FileValidator;

impl ConstraintValidatorInterface for FileValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<File>(constraint)?;
        validate_file(value, constraint, context)
    }
}

/// `FileValidator::validate()` with its constraint (also `Image`'s and
/// `Video`'s parent call).
#[expect(
    clippy::too_many_lines,
    reason = "one upstream method, kept whole to compare"
)]
pub fn validate_file(
    value: &Value,
    constraint: &File,
    context: &mut ExecutionContext,
) -> Result<(), Error> {
    if value.is_null() || matches!(value, Value::String(s) if s.as_bytes().is_empty()) {
        return Ok(());
    }

    let object = match value {
        Value::Object(object) => Some(object.as_ref()),
        _ => None,
    };
    let uploaded = object.filter(|o| o.instance_of(UPLOADED_FILE));

    if let Some(uploaded) = uploaded
        && !call(uploaded, "isValid")?.is_truthy()
    {
        let error = php_value::ops::to_int(&call(uploaded, "getError")?);
        let (message, code) = match error {
            UPLOAD_ERR_INI_SIZE => {
                let ini_limit_size = UploadedFile::get_max_filesize();
                let (limit_in_bytes, binary_format) = match constraint.max_size {
                    Some(max_size)
                        if truthy(Some(max_size)) && as_f64(max_size) < as_f64(ini_limit_size) =>
                    {
                        (max_size, constraint.binary_format.unwrap_or(false))
                    }
                    _ => (ini_limit_size, constraint.binary_format.unwrap_or(true)),
                };

                let (_, limit_as_string, suffix) =
                    factorize_sizes(0, limit_in_bytes, binary_format);
                context
                    .build_violation(constraint.upload_ini_size_error_message.as_str())?
                    .set_parameter("{{ limit }}", limit_as_string)
                    .set_parameter("{{ suffix }}", suffix)
                    .set_code(&UPLOAD_ERR_INI_SIZE.to_string())
                    .add_violation()?;

                return Ok(());
            }
            UPLOAD_ERR_FORM_SIZE => (&constraint.upload_form_size_error_message, error),
            UPLOAD_ERR_PARTIAL => (&constraint.upload_partial_error_message, error),
            UPLOAD_ERR_NO_FILE => (&constraint.upload_no_file_error_message, error),
            UPLOAD_ERR_NO_TMP_DIR => (&constraint.upload_no_tmp_dir_error_message, error),
            UPLOAD_ERR_CANT_WRITE => (&constraint.upload_cant_write_error_message, error),
            UPLOAD_ERR_EXTENSION => (&constraint.upload_extension_error_message, error),
            _ => (&constraint.upload_error_message, error),
        };
        context
            .build_violation(message.as_str())?
            .set_code(&code.to_string())
            .add_violation()?;

        return Ok(());
    }

    let file_object = object.filter(|o| o.instance_of(FILE_OBJECT));
    let path_value = match (value, file_object) {
        (_, Some(file)) => call(file, "getPathname")?,
        (Value::Array(_) | Value::Resource(_), _) => {
            return Err(Error::unexpected_value(value, "string"));
        }
        (Value::Object(object), None) => Value::String(
            object
                .to_php_string()
                .ok_or_else(|| Error::unexpected_value(value, "string"))?,
        ),
        (scalar, None) => Value::String(string(scalar)),
    };
    let path = string(&path_value);
    // show the client name of an uploaded file, not the path of its
    // temporary file
    let file = format_value(
        &client_original_name(value).map_or(path_value, Value::String),
        Format::NONE,
    );
    let fs_path = path::to_path(path.as_bytes());
    let fs_path: &Path = fs_path.as_deref().unwrap_or_else(|| Path::new(""));

    if !fs_path.is_file() {
        context
            .build_violation(constraint.not_found_message.as_str())?
            .set_parameter("{{ file }}", file)
            .set_code(File::NOT_FOUND_ERROR)
            .add_violation()?;

        return Ok(());
    }

    if std::fs::File::open(fs_path).is_err() {
        context
            .build_violation(constraint.not_readable_message.as_str())?
            .set_parameter("{{ file }}", file)
            .set_code(File::NOT_READABLE_ERROR)
            .add_violation()?;

        return Ok(());
    }

    let basename = match uploaded {
        Some(uploaded) => string(&call(uploaded, "getClientOriginalName")?),
        None => PhpString::from(path::basename(path.as_bytes()).to_vec()),
    };
    let basename_bytes = basename.as_bytes();
    let filename_charset = constraint.filename_charset.clone().or_else(|| {
        (constraint.filename_count_unit != FilenameCountUnit::Bytes).then(|| "UTF-8".to_owned())
    });

    let mut invalid_filename_charset = filename_charset.is_some();
    if invalid_filename_charset {
        // mb_check_encoding($basename, $constraint->filenameCharset): an
        // unknown encoding is a ValueError, and the name stays invalid.
        let check = constraint.filename_charset.as_deref().unwrap_or("UTF-8");
        if let Some(charset) = Charset::from_name(check) {
            invalid_filename_charset = !charset.check(basename_bytes);
        }
    }

    let filename_length = if invalid_filename_charset {
        Some(0)
    } else {
        match constraint.filename_count_unit {
            FilenameCountUnit::Bytes => Some(basename_bytes.len()),
            FilenameCountUnit::Codepoints => filename_charset
                .as_deref()
                .and_then(Charset::from_name)
                .map(|charset| charset.strlen(basename_bytes)),
            FilenameCountUnit::Graphemes => {
                std::str::from_utf8(basename_bytes).ok().map(intl::strlen)
            }
        }
    };

    let Some(filename_length) = filename_length.filter(|_| !invalid_filename_charset) else {
        context
            .build_violation(constraint.filename_charset_message.as_str())?
            .set_parameter(
                "{{ name }}",
                format_value(&Value::String(basename.clone()), Format::NONE),
            )
            .set_parameter(
                "{{ charset }}",
                filename_charset.map_or(Value::Null, |c| Value::from(c.as_str())),
            )
            .set_code(File::FILENAME_INVALID_CHARACTERS)
            .add_violation()?;

        return Ok(());
    };

    if let Some(max_length) = constraint.filename_max_length
        && max_length != 0
        && max_length < i64::try_from(filename_length).unwrap_or(i64::MAX)
    {
        context
            .build_violation(constraint.filename_too_long_message.as_str())?
            .set_parameter(
                "{{ filename_max_length }}",
                format_value(&Value::Int(max_length), Format::NONE),
            )
            .set_code(File::FILENAME_TOO_LONG)
            .set_plural(max_length)
            .add_violation()?;

        return Ok(());
    }

    let size_in_bytes =
        std::fs::metadata(fs_path).map_or(0, |m| i64::try_from(m.len()).unwrap_or(i64::MAX));
    if size_in_bytes == 0 {
        context
            .build_violation(constraint.disallow_empty_message.as_str())?
            .set_parameter("{{ file }}", file)
            .set_parameter(
                "{{ name }}",
                format_value(&Value::String(basename.clone()), Format::NONE),
            )
            .set_code(File::EMPTY_ERROR)
            .add_violation()?;

        return Ok(());
    }

    if let Some(limit_in_bytes) = constraint.max_size.filter(|n| truthy(Some(*n))) {
        #[expect(clippy::cast_precision_loss, reason = "PHP's int to float comparison")]
        let too_large = match limit_in_bytes {
            Number::Int(limit) => size_in_bytes > limit,
            Number::Float(limit) => size_in_bytes as f64 > limit,
        };
        if too_large {
            let (size_as_string, limit_as_string, suffix) = factorize_sizes(
                size_in_bytes,
                limit_in_bytes,
                constraint.binary_format.unwrap_or(false),
            );
            context
                .build_violation(constraint.max_size_message.as_str())?
                .set_parameter("{{ file }}", file)
                .set_parameter("{{ size }}", size_as_string)
                .set_parameter("{{ limit }}", limit_as_string)
                .set_parameter("{{ suffix }}", suffix)
                .set_parameter(
                    "{{ name }}",
                    format_value(&Value::String(basename.clone()), Format::NONE),
                )
                .set_code(File::TOO_LARGE_ERROR)
                .add_violation()?;

            return Ok(());
        }
    }

    let mut mime_types = array_values(&constraint.mime_types);

    if constraint.extensions.is_truthy() {
        let file_extension = path::basename_extension(basename_bytes).to_ascii_lowercase();

        let mut found = false;
        let mut normalized_extensions = Vec::new();
        let extensions = match &constraint.extensions {
            Value::Array(array) => array.clone(),
            other => {
                let mut array = PhpArray::new();
                array.insert(0_i64, other.clone());
                array
            }
        };
        for (k, v) in extensions.iter() {
            let (k, v) = match k.as_str() {
                Some(k) => (Value::String(k.clone()), Some(v.clone())),
                None => (v.clone(), None),
            };

            normalized_extensions.push(k.clone());

            if !matches!(&k, Value::String(k) if k.as_bytes() == file_extension.as_slice()) {
                continue;
            }

            found = true;
            let v = match v {
                Some(v) => array_values(&v),
                None => MimeTypes::get_default()
                    .get_mime_types(&string(&k).to_string_lossy())
                    .into_iter()
                    .map(|m| Value::from(m.as_str()))
                    .collect(),
            };

            // when the configured mime types share none with the ones of the matched
            // extension, keep the configured ones so that the file is still checked
            mime_types = if mime_types.is_empty() {
                v
            } else {
                let common: Vec<Value> = v
                    .into_iter()
                    .filter(|m| mime_types.iter().any(|t| string(t) == string(m)))
                    .collect();
                if common.is_empty() {
                    mime_types
                } else {
                    common
                }
            };
            break;
        }

        if !found {
            context
                .build_violation(constraint.extensions_message.as_str())?
                .set_parameter("{{ file }}", file.clone())
                .set_parameter(
                    "{{ extension }}",
                    format_value(
                        &Value::String(PhpString::from(file_extension)),
                        Format::NONE,
                    ),
                )
                .set_parameter(
                    "{{ extensions }}",
                    format_values(&normalized_extensions, Format::NONE),
                )
                .set_parameter(
                    "{{ name }}",
                    format_value(&Value::String(basename.clone()), Format::NONE),
                )
                .set_code(File::INVALID_EXTENSION_ERROR)
                .add_violation()?;
        }
    }

    if !mime_types.is_empty() {
        let mime = match file_object {
            Some(file) => call(file, "getMimeType")?,
            None => MimeTypes::get_default()
                .guess_mime_type(path.as_bytes())
                .map_err(|e| Error::new(Class::Logic, e.to_string()))?
                .map_or(Value::Null, |m| Value::from(m.as_str())),
        };
        let mime_string = match &mime {
            Value::String(mime) => Some(mime.clone()),
            _ => None,
        };

        for mime_type in &mime_types {
            let mime_type = string(mime_type);
            if let Some(mime) = &mime_string
                && mime_type.as_bytes() == mime.as_bytes()
            {
                return Ok(());
            }

            // strstr($mimeType, '/*', true)
            let bytes = mime_type.as_bytes();
            if let Some(at) = bytes.windows(2).position(|w| w == b"/*") {
                let discrete = &bytes[..at];
                if !discrete.is_empty()
                    && discrete != b"0"
                    && let Some(mime) = &mime_string
                    && let Some(slash) = mime.as_bytes().iter().position(|b| *b == b'/')
                    && &mime.as_bytes()[..slash] == discrete
                {
                    return Ok(());
                }
            }
        }

        context
            .build_violation(constraint.mime_types_message.as_str())?
            .set_parameter("{{ file }}", file)
            .set_parameter("{{ type }}", format_value(&mime, Format::NONE))
            .set_parameter("{{ types }}", format_values(&mime_types, Format::NONE))
            .set_parameter(
                "{{ name }}",
                format_value(&Value::String(basename), Format::NONE),
            )
            .set_code(File::INVALID_MIME_TYPE_ERROR)
            .add_violation()?;
    }

    Ok(())
}

/// `(array) $value`'s values.
fn array_values(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(array) => array.values().cloned().collect(),
        Value::Null => Vec::new(),
        other => vec![other.clone()],
    }
}
