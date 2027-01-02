//! Port of Symfony\Component\Validator\Constraints\Image.php and
//! ImageValidator.php: a [`File`] that is an image of allowed size,
//! pixels, ratio and orientation.
//!
//! The size of an image is [`getimagesize()`](crate::php::getimagesize)'s
//! (GIF, JPEG, PNG, BMP and WebP; another type PHP reads is an
//! `Unsupported` error). An SVG's size is read from its `width`, `height`
//! and `viewBox` attributes, as upstream does.
//!
//! `detectCorrupted` needs GD's `imagecreatefromstring()`, which is not
//! ported: it is upstream's `LogicException` for PHP without GD (the PHP
//! oracle has no GD either).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Image.php Constraints/ImageValidator.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::numeric::{Number, float_to_string};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value, path};
use symfony_mime::{MimeTypeGuesser, MimeTypes};
use symfony_stopwatch::php::round;

use crate::constraint::{Constraint, ConstraintBase, ConstraintRef};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::file::{File, FileOptions, validate_file};
use crate::constraints::{ClassName, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::php::getimagesize::getimagesize;

/// The options of [`Image`] (`new Image(...)`'s named arguments), with
/// those of [`File`].
#[derive(Debug, Clone, Default)]
pub struct ImageOptions {
    /// The `File` options.
    pub file: FileOptions,
    pub min_width: Option<i64>,
    pub max_width: Option<i64>,
    pub max_height: Option<i64>,
    pub min_height: Option<i64>,
    pub max_ratio: Option<Number>,
    pub min_ratio: Option<Number>,
    pub min_pixels: Option<Number>,
    pub max_pixels: Option<Number>,
    pub allow_square: Option<bool>,
    pub allow_landscape: Option<bool>,
    pub allow_portrait: Option<bool>,
    pub detect_corrupted: Option<bool>,
    pub size_not_detected_message: Option<String>,
    pub max_width_message: Option<String>,
    pub min_width_message: Option<String>,
    pub max_height_message: Option<String>,
    pub min_height_message: Option<String>,
    pub min_pixels_message: Option<String>,
    pub max_pixels_message: Option<String>,
    pub max_ratio_message: Option<String>,
    pub min_ratio_message: Option<String>,
    pub allow_square_message: Option<String>,
    pub allow_landscape_message: Option<String>,
    pub allow_portrait_message: Option<String>,
    pub corrupted_message: Option<String>,
}

/// The `Image` constraint.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's public bool properties"
)]
pub struct Image {
    /// The `File` properties.
    pub file: File,
    pub min_width: Option<i64>,
    pub max_width: Option<i64>,
    pub max_height: Option<i64>,
    pub min_height: Option<i64>,
    pub max_ratio: Option<Number>,
    pub min_ratio: Option<Number>,
    pub min_pixels: Option<Number>,
    pub max_pixels: Option<Number>,
    pub allow_square: bool,
    pub allow_landscape: bool,
    pub allow_portrait: bool,
    pub detect_corrupted: bool,
    pub size_not_detected_message: String,
    pub max_width_message: String,
    pub min_width_message: String,
    pub max_height_message: String,
    pub min_height_message: String,
    pub min_pixels_message: String,
    pub max_pixels_message: String,
    pub max_ratio_message: String,
    pub min_ratio_message: String,
    pub allow_square_message: String,
    pub allow_landscape_message: String,
    pub allow_portrait_message: String,
    pub corrupted_message: String,
}

impl Image {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Image";
    // the constants of `File`
    pub const NOT_FOUND_ERROR: &'static str = File::NOT_FOUND_ERROR;
    pub const NOT_READABLE_ERROR: &'static str = File::NOT_READABLE_ERROR;
    pub const EMPTY_ERROR: &'static str = File::EMPTY_ERROR;
    pub const TOO_LARGE_ERROR: &'static str = File::TOO_LARGE_ERROR;
    pub const INVALID_MIME_TYPE_ERROR: &'static str = File::INVALID_MIME_TYPE_ERROR;
    pub const INVALID_EXTENSION_ERROR: &'static str = File::INVALID_EXTENSION_ERROR;
    pub const FILENAME_TOO_LONG: &'static str = File::FILENAME_TOO_LONG;
    pub const FILENAME_INVALID_CHARACTERS: &'static str = File::FILENAME_INVALID_CHARACTERS;
    pub const SIZE_NOT_DETECTED_ERROR: &'static str = "6d55c3f4-e58e-4fe3-91ee-74b492199956";
    pub const TOO_WIDE_ERROR: &'static str = "7f87163d-878f-47f5-99ba-a8eb723a1ab2";
    pub const TOO_NARROW_ERROR: &'static str = "9afbd561-4f90-4a27-be62-1780fc43604a";
    pub const TOO_HIGH_ERROR: &'static str = "7efae81c-4877-47ba-aa65-d01ccb0d4645";
    pub const TOO_LOW_ERROR: &'static str = "aef0cb6a-c07f-4894-bc08-1781420d7b4c";
    pub const TOO_FEW_PIXEL_ERROR: &'static str = "1b06b97d-ae48-474e-978f-038a74854c43";
    pub const TOO_MANY_PIXEL_ERROR: &'static str = "ee0804e8-44db-4eac-9775-be91aaf72ce1";
    pub const RATIO_TOO_BIG_ERROR: &'static str = "70cafca6-168f-41c9-8c8c-4e47a52be643";
    pub const RATIO_TOO_SMALL_ERROR: &'static str = "59b8c6ef-bcf2-4ceb-afff-4642ed92f12e";
    pub const SQUARE_NOT_ALLOWED_ERROR: &'static str = "5d41425b-facb-47f7-a55a-de9fbe45cb46";
    pub const LANDSCAPE_NOT_ALLOWED_ERROR: &'static str = "6f895685-7cf2-4d65-b3da-9029c5581d88";
    pub const PORTRAIT_NOT_ALLOWED_ERROR: &'static str = "65608156-77da-4c79-a88c-02ef6d18c782";
    pub const CORRUPTED_IMAGE_ERROR: &'static str = "5d4163f3-648f-4e39-87fd-cc5ea7aad2d1";

    /// `ERROR_NAMES`, with those of the base class (upstream's list).
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (File::NOT_FOUND_ERROR, "NOT_FOUND_ERROR"),
        (File::NOT_READABLE_ERROR, "NOT_READABLE_ERROR"),
        (File::EMPTY_ERROR, "EMPTY_ERROR"),
        (File::TOO_LARGE_ERROR, "TOO_LARGE_ERROR"),
        (File::INVALID_MIME_TYPE_ERROR, "INVALID_MIME_TYPE_ERROR"),
        (File::INVALID_EXTENSION_ERROR, "INVALID_EXTENSION_ERROR"),
        (File::FILENAME_TOO_LONG, "FILENAME_TOO_LONG"),
        (
            File::FILENAME_INVALID_CHARACTERS,
            "FILENAME_INVALID_CHARACTERS",
        ),
        (Self::SIZE_NOT_DETECTED_ERROR, "SIZE_NOT_DETECTED_ERROR"),
        (Self::TOO_WIDE_ERROR, "TOO_WIDE_ERROR"),
        (Self::TOO_NARROW_ERROR, "TOO_NARROW_ERROR"),
        (Self::TOO_HIGH_ERROR, "TOO_HIGH_ERROR"),
        (Self::TOO_LOW_ERROR, "TOO_LOW_ERROR"),
        (Self::TOO_FEW_PIXEL_ERROR, "TOO_FEW_PIXEL_ERROR"),
        (Self::TOO_MANY_PIXEL_ERROR, "TOO_MANY_PIXEL_ERROR"),
        (Self::RATIO_TOO_BIG_ERROR, "RATIO_TOO_BIG_ERROR"),
        (Self::RATIO_TOO_SMALL_ERROR, "RATIO_TOO_SMALL_ERROR"),
        (Self::SQUARE_NOT_ALLOWED_ERROR, "SQUARE_NOT_ALLOWED_ERROR"),
        (
            Self::LANDSCAPE_NOT_ALLOWED_ERROR,
            "LANDSCAPE_NOT_ALLOWED_ERROR",
        ),
        (
            Self::PORTRAIT_NOT_ALLOWED_ERROR,
            "PORTRAIT_NOT_ALLOWED_ERROR",
        ),
        (Self::CORRUPTED_IMAGE_ERROR, "CORRUPTED_IMAGE_ERROR"),
    ];

    /// `new Image(...)`.
    ///
    /// # Errors
    ///
    /// As `new File(...)`.
    pub fn new(options: ImageOptions) -> Result<Self, Error> {
        let mime_types_message_given = options.file.mime_types_message.is_some();
        let mut file_options = options.file;
        // `public string $mimeTypesMessage = 'This file is not a valid image.'`
        file_options
            .mime_types_message
            .get_or_insert_with(|| "This file is not a valid image.".to_owned());
        let mut file = File::new(file_options)?;

        let empty = |value: &Value| matches!(value, Value::Array(a) if a.is_empty());
        if empty(&file.mime_types) && empty(&file.extensions) {
            file.mime_types = Value::from("image/*");
        }

        let image_wildcard = match &file.mime_types {
            Value::Array(array) => array
                .values()
                .any(|v| matches!(v, Value::String(s) if s.as_bytes() == b"image/*")),
            Value::String(s) => s.as_bytes() == b"image/*",
            _ => false,
        };
        if !image_wildcard && !mime_types_message_given {
            "The mime type of the file is invalid ({{ type }}). Allowed mime types are {{ types }}."
                .clone_into(&mut file.mime_types_message);
        }

        let msg =
            |value: Option<String>, default: &str| value.unwrap_or_else(|| default.to_owned());
        Ok(Self {
            file,
            min_width: options.min_width,
            max_width: options.max_width,
            max_height: options.max_height,
            min_height: options.min_height,
            max_ratio: options.max_ratio,
            min_ratio: options.min_ratio,
            min_pixels: options.min_pixels,
            max_pixels: options.max_pixels,
            allow_square: options.allow_square.unwrap_or(true),
            allow_landscape: options.allow_landscape.unwrap_or(true),
            allow_portrait: options.allow_portrait.unwrap_or(true),
            detect_corrupted: options.detect_corrupted.unwrap_or(false),
            size_not_detected_message: msg(
                options.size_not_detected_message,
                "The size of the image could not be detected.",
            ),
            max_width_message: msg(
                options.max_width_message,
                "The image width is too big ({{ width }}px). Allowed maximum width is {{ max_width }}px.",
            ),
            min_width_message: msg(
                options.min_width_message,
                "The image width is too small ({{ width }}px). Minimum width expected is {{ min_width }}px.",
            ),
            max_height_message: msg(
                options.max_height_message,
                "The image height is too big ({{ height }}px). Allowed maximum height is {{ max_height }}px.",
            ),
            min_height_message: msg(
                options.min_height_message,
                "The image height is too small ({{ height }}px). Minimum height expected is {{ min_height }}px.",
            ),
            min_pixels_message: msg(
                options.min_pixels_message,
                "The image has too few pixels ({{ pixels }} pixels). Minimum amount expected is {{ min_pixels }} pixels.",
            ),
            max_pixels_message: msg(
                options.max_pixels_message,
                "The image has too many pixels ({{ pixels }} pixels). Maximum amount expected is {{ max_pixels }} pixels.",
            ),
            max_ratio_message: msg(
                options.max_ratio_message,
                "The image ratio is too big ({{ ratio }}). Allowed maximum ratio is {{ max_ratio }}.",
            ),
            min_ratio_message: msg(
                options.min_ratio_message,
                "The image ratio is too small ({{ ratio }}). Minimum ratio expected is {{ min_ratio }}.",
            ),
            allow_square_message: msg(
                options.allow_square_message,
                "The image is square ({{ width }}x{{ height }}px). Square images are not allowed.",
            ),
            allow_landscape_message: msg(
                options.allow_landscape_message,
                "The image is landscape oriented ({{ width }}x{{ height }}px). Landscape oriented images are not allowed.",
            ),
            allow_portrait_message: msg(
                options.allow_portrait_message,
                "The image is portrait oriented ({{ width }}x{{ height }}px). Portrait oriented images are not allowed.",
            ),
            corrupted_message: msg(options.corrupted_message, "The image file is corrupted."),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = self.file.php_properties();
        let int = |n: Option<i64>| n.map_or(Value::Null, Value::Int);
        properties.insert("minWidth", int(self.min_width));
        properties.insert("maxWidth", int(self.max_width));
        properties.insert("maxHeight", int(self.max_height));
        properties.insert("minHeight", int(self.min_height));
        properties.insert("maxRatio", number_value(self.max_ratio));
        properties.insert("minRatio", number_value(self.min_ratio));
        properties.insert("minPixels", number_value(self.min_pixels));
        properties.insert("maxPixels", number_value(self.max_pixels));
        properties.insert("allowSquare", Value::Bool(self.allow_square));
        properties.insert("allowLandscape", Value::Bool(self.allow_landscape));
        properties.insert("allowPortrait", Value::Bool(self.allow_portrait));
        properties.insert("detectCorrupted", Value::Bool(self.detect_corrupted));
        for (name, message) in [
            ("sizeNotDetectedMessage", &self.size_not_detected_message),
            ("maxWidthMessage", &self.max_width_message),
            ("minWidthMessage", &self.min_width_message),
            ("maxHeightMessage", &self.max_height_message),
            ("minHeightMessage", &self.min_height_message),
            ("minPixelsMessage", &self.min_pixels_message),
            ("maxPixelsMessage", &self.max_pixels_message),
            ("maxRatioMessage", &self.max_ratio_message),
            ("minRatioMessage", &self.min_ratio_message),
            ("allowSquareMessage", &self.allow_square_message),
            ("allowLandscapeMessage", &self.allow_landscape_message),
            ("allowPortraitMessage", &self.allow_portrait_message),
            ("corruptedMessage", &self.corrupted_message),
        ] {
            properties.insert(name, Value::from(message.as_str()));
        }
        properties
    }
}

pub(super) fn number_value(number: Option<Number>) -> Value {
    match number {
        Some(Number::Int(n)) => Value::Int(n),
        Some(Number::Float(f)) => Value::Float(f),
        None => Value::Null,
    }
}

impl ClassName for Image {
    const NAME: &'static str = Self::CLASS;
}

impl PhpObject for Image {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.php_properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        crate::constraint::is_constraint_class(class) || class.eq_ignore_ascii_case(File::CLASS)
    }
}

impl Constraint for Image {
    fn base(&self) -> &ConstraintBase {
        &self.file.base
    }

    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }

    fn constraint_eq(&self, other: &dyn Constraint) -> bool {
        other
            .downcast_ref::<Self>()
            .is_some_and(|other| self == other)
    }

    fn clone_constraint(&self) -> ConstraintRef {
        std::sync::Arc::new(self.clone())
    }
}

/// `ImageValidator::SVG_NUMBER`: possessive quantifiers, so that a run of
/// digits can be matched in one way only and a number followed by something
/// unexpected is rejected without trying every split of its digits.
const SVG_NUMBER: &str = r"-?(?:[0-9]*+\.)?[0-9]++(?:e[+-]?[0-9]++)?";

/// The unit of `ImageValidator::SVG_LENGTH`.
const SVG_UNIT: &str = "(?i:px|in|cm|mm|pt|pc|q)?";

/// `ImageValidator::SVG_ROOT`: skips what can come before the root element,
/// so that only its own attributes are read.
const SVG_ROOT: &str = r"\A(?:\xEF\xBB\xBF)?(?:\s++|<\?(?:[^?]++|\?(?!>))*+\?>|<!--(?:[^-]++|-(?!->))*+-->|<!DOCTYPE[^\[>]*+(?:\[[^\]]*+\])?\s*+>)*+<svg(?::svg)?";

/// The rest of `ImageValidator::SVG_ATTRIBUTE`: skips complete attributes,
/// so that text inside their values cannot be read as a size.
const SVG_ATTRIBUTE: &str =
    r#"(?=[^<>]++>)(?:\s++[^\s=<>]++\s*+=\s*+(?:"[^"<>]*+"|'[^'<>]*+'))*?\s++"#;

/// `ImageValidator::SVG_SEPARATOR`.
const SVG_SEPARATOR: &str = r"(?:\s*+,\s*+|\s++)";

/// `ImageValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImageValidator;

impl ConstraintValidatorInterface for ImageValidator {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept whole to compare"
    )]
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Image>(constraint)?;

        let violations = context.get_violations().count();

        validate_file(value, &constraint.file, context)?;

        let failed = context.get_violations().count() != violations;

        if failed || value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if constraint.min_width.is_none()
            && constraint.max_width.is_none()
            && constraint.min_height.is_none()
            && constraint.max_height.is_none()
            && constraint.min_pixels.is_none()
            && constraint.max_pixels.is_none()
            && constraint.min_ratio.is_none()
            && constraint.max_ratio.is_none()
            && constraint.allow_square
            && constraint.allow_landscape
            && constraint.allow_portrait
            && !constraint.detect_corrupted
        {
            return Ok(());
        }

        let file_object = match value {
            Value::Object(object) if object.instance_of(FILE_OBJECT) => Some(object.as_ref()),
            _ => None,
        };
        let path = value.to_php_string().unwrap_or_default();

        let is_svg = is_svg(file_object, &path)?;

        let size = if is_svg {
            svg_size(file_object, &path)?
        } else {
            image_size(&path)?
        };

        let Some((width, height)) =
            size.filter(|(w, h)| !matches!(w, Number::Int(0)) && !matches!(h, Number::Int(0)))
        else {
            context
                .build_violation(constraint.size_not_detected_message.as_str())?
                .set_code(Image::SIZE_NOT_DETECTED_ERROR)
                .add_violation()?;

            return Ok(());
        };

        if !is_svg && let Some(min_width) = constraint.min_width.filter(|w| *w != 0) {
            if min_width < 0 {
                return Err(definition(format!(
                    "\"{min_width}\" is not a valid minimum width."
                )));
            }

            if as_f64(width) < int_f64(min_width) {
                context
                    .build_violation(constraint.min_width_message.as_str())?
                    .set_parameter("{{ width }}", number(width))
                    .set_parameter("{{ min_width }}", Value::Int(min_width))
                    .set_code(Image::TOO_NARROW_ERROR)
                    .add_violation()?;

                return Ok(());
            }
        }

        if !is_svg && let Some(max_width) = constraint.max_width.filter(|w| *w != 0) {
            if max_width < 0 {
                return Err(definition(format!(
                    "\"{max_width}\" is not a valid maximum width."
                )));
            }

            if as_f64(width) > int_f64(max_width) {
                context
                    .build_violation(constraint.max_width_message.as_str())?
                    .set_parameter("{{ width }}", number(width))
                    .set_parameter("{{ max_width }}", Value::Int(max_width))
                    .set_code(Image::TOO_WIDE_ERROR)
                    .add_violation()?;

                return Ok(());
            }
        }

        if !is_svg && let Some(min_height) = constraint.min_height.filter(|h| *h != 0) {
            if min_height < 0 {
                return Err(definition(format!(
                    "\"{min_height}\" is not a valid minimum height."
                )));
            }

            if as_f64(height) < int_f64(min_height) {
                context
                    .build_violation(constraint.min_height_message.as_str())?
                    .set_parameter("{{ height }}", number(height))
                    .set_parameter("{{ min_height }}", Value::Int(min_height))
                    .set_code(Image::TOO_LOW_ERROR)
                    .add_violation()?;

                return Ok(());
            }
        }

        if !is_svg && let Some(max_height) = constraint.max_height.filter(|h| *h != 0) {
            if max_height < 0 {
                return Err(definition(format!(
                    "\"{max_height}\" is not a valid maximum height."
                )));
            }

            if as_f64(height) > int_f64(max_height) {
                context
                    .build_violation(constraint.max_height_message.as_str())?
                    .set_parameter("{{ height }}", number(height))
                    .set_parameter("{{ max_height }}", Value::Int(max_height))
                    .set_code(Image::TOO_HIGH_ERROR)
                    .add_violation()?;
            }
        }

        let pixels = multiply(width, height);

        if !is_svg && let Some(min_pixels) = constraint.min_pixels {
            if !is_digits(min_pixels) {
                return Err(definition(format!(
                    "\"{}\" is not a valid minimum amount of pixels.",
                    number_string(min_pixels)
                )));
            }

            if as_f64(pixels) < as_f64(min_pixels) {
                context
                    .build_violation(constraint.min_pixels_message.as_str())?
                    .set_parameter("{{ pixels }}", number(pixels))
                    .set_parameter("{{ min_pixels }}", number(min_pixels))
                    .set_parameter("{{ height }}", number(height))
                    .set_parameter("{{ width }}", number(width))
                    .set_code(Image::TOO_FEW_PIXEL_ERROR)
                    .add_violation()?;
            }
        }

        if !is_svg && let Some(max_pixels) = constraint.max_pixels {
            if !is_digits(max_pixels) {
                return Err(definition(format!(
                    "\"{}\" is not a valid maximum amount of pixels.",
                    number_string(max_pixels)
                )));
            }

            if as_f64(pixels) > as_f64(max_pixels) {
                context
                    .build_violation(constraint.max_pixels_message.as_str())?
                    .set_parameter("{{ pixels }}", number(pixels))
                    .set_parameter("{{ max_pixels }}", number(max_pixels))
                    .set_parameter("{{ height }}", number(height))
                    .set_parameter("{{ width }}", number(width))
                    .set_code(Image::TOO_MANY_PIXEL_ERROR)
                    .add_violation()?;
            }
        }

        let ratio = round(as_f64(width) / as_f64(height), 2);

        if let Some(min_ratio) = constraint.min_ratio {
            let min_ratio = round(as_f64(min_ratio), 2);
            if ratio < min_ratio {
                context
                    .build_violation(constraint.min_ratio_message.as_str())?
                    .set_parameter("{{ ratio }}", Value::Float(ratio))
                    .set_parameter("{{ min_ratio }}", Value::Float(min_ratio))
                    .set_code(Image::RATIO_TOO_SMALL_ERROR)
                    .add_violation()?;
            }
        }

        if let Some(max_ratio) = constraint.max_ratio {
            let max_ratio = round(as_f64(max_ratio), 2);
            if ratio > max_ratio {
                context
                    .build_violation(constraint.max_ratio_message.as_str())?
                    .set_parameter("{{ ratio }}", Value::Float(ratio))
                    .set_parameter("{{ max_ratio }}", Value::Float(max_ratio))
                    .set_code(Image::RATIO_TOO_BIG_ERROR)
                    .add_violation()?;
            }
        }

        let (w, h) = (as_f64(width), as_f64(height));

        #[expect(clippy::float_cmp, reason = "PHP's `$width == $height`")]
        let square = w == h;
        if !constraint.allow_square && square {
            context
                .build_violation(constraint.allow_square_message.as_str())?
                .set_parameter("{{ width }}", number(width))
                .set_parameter("{{ height }}", number(height))
                .set_code(Image::SQUARE_NOT_ALLOWED_ERROR)
                .add_violation()?;
        }

        if !constraint.allow_landscape && w > h {
            context
                .build_violation(constraint.allow_landscape_message.as_str())?
                .set_parameter("{{ width }}", number(width))
                .set_parameter("{{ height }}", number(height))
                .set_code(Image::LANDSCAPE_NOT_ALLOWED_ERROR)
                .add_violation()?;
        }

        if !constraint.allow_portrait && w < h {
            context
                .build_violation(constraint.allow_portrait_message.as_str())?
                .set_parameter("{{ width }}", number(width))
                .set_parameter("{{ height }}", number(height))
                .set_code(Image::PORTRAIT_NOT_ALLOWED_ERROR)
                .add_violation()?;
        }

        if constraint.detect_corrupted {
            // function_exists('imagecreatefromstring'): GD is not ported
            return Err(Error::new(
                Class::Logic,
                "Corrupted images detection requires installed and enabled GD extension.",
            ));
        }

        Ok(())
    }
}

/// http-foundation's `File` class.
const FILE_OBJECT: &str = "Symfony\\Component\\HttpFoundation\\File\\File";

pub(super) fn definition(message: String) -> Error {
    Error::new(Class::ConstraintDefinition, message)
}

/// `ctype_digit((string) $number)`.
fn is_digits(number: Number) -> bool {
    let text = number_string(number);
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// `(string) $number`.
fn number_string(number: Number) -> String {
    match number {
        Number::Int(n) => n.to_string(),
        Number::Float(f) => float_to_string(f),
    }
}

pub(super) fn number(number: Number) -> Value {
    number_value(Some(number))
}

#[expect(clippy::cast_precision_loss, reason = "PHP's int to float comparison")]
pub(super) const fn int_f64(n: i64) -> f64 {
    n as f64
}

pub(super) const fn as_f64(number: Number) -> f64 {
    match number {
        Number::Int(n) => int_f64(n),
        Number::Float(f) => f,
    }
}

/// `$width * $height`: a float when either is, or past `PHP_INT_MAX`.
pub(super) fn multiply(a: Number, b: Number) -> Number {
    match (a, b) {
        (Number::Int(a), Number::Int(b)) => a
            .checked_mul(b)
            .map_or_else(|| Number::Float(int_f64(a) * int_f64(b)), Number::Int),
        _ => Number::Float(as_f64(a) * as_f64(b)),
    }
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

/// `isSvg($value)`.
fn is_svg(file_object: Option<&dyn PhpObject>, path: &PhpString) -> Result<bool, Error> {
    let mime = match file_object {
        Some(file) => call(file, "getMimeType")?
            .to_php_string()
            .map(|m| m.to_string_lossy().into_owned()),
        None => MimeTypes::get_default()
            .guess_mime_type(path.as_bytes())
            .map_err(|e| Error::new(Class::Logic, e.to_string()))?,
    };
    Ok(mime.as_deref() == Some("image/svg+xml"))
}

/// `@getimagesize($value)`'s width and height.
fn image_size(path: &PhpString) -> Result<Option<(Number, Number)>, Error> {
    let Some(fs_path) = path::to_path(path.as_bytes()) else {
        return Ok(None);
    };
    let Ok(file) = std::fs::File::open(fs_path) else {
        return Ok(None);
    };
    Ok(getimagesize(std::io::BufReader::new(file))?
        .map(|size| (Number::Int(size.width), Number::Int(size.height))))
}

/// `getSvgSize($value)`.
fn svg_size(
    file_object: Option<&dyn PhpObject>,
    path: &PhpString,
) -> Result<Option<(Number, Number)>, Error> {
    let content = if let Some(file) = file_object {
        call(file, "getContent")?
            .to_php_string()
            .unwrap_or_default()
    } else {
        let read = path::to_path(path.as_bytes()).and_then(|p| std::fs::read(p).ok());
        let Some(content) = read else {
            return Err(Error::new(
                Class::Runtime,
                format!("The file \"{}\" cannot be read.", path.to_string_lossy()),
            ));
        };
        PhpString::from(content)
    };
    let content = content.as_bytes();

    let length = |name: &str| -> Result<Option<Number>, Error> {
        let pattern = format!(
            "/{SVG_ROOT}{SVG_ATTRIBUTE}{name}\\s*+=\\s*+(?<quote>[\"'])(?<{name}>{SVG_NUMBER}{SVG_UNIT})\\k<quote>/"
        );
        Ok(groups(&pattern, content)?.and_then(|groups| {
            groups
                .get(1)
                .map(|length| convert_svg_length_to_pixels(length))
        }))
    };
    let mut width = length("width")?;
    let mut height = length("height")?;

    let view_box = format!(
        "/{SVG_ROOT}{SVG_ATTRIBUTE}viewBox\\s*+=\\s*+(?<quote>[\"'])\\s*+{SVG_NUMBER}{SVG_SEPARATOR}{SVG_NUMBER}{SVG_SEPARATOR}(?<width>{SVG_NUMBER}){SVG_SEPARATOR}(?<height>{SVG_NUMBER})\\s*+\\k<quote>/"
    );
    if let Some([_, view_box_width, view_box_height]) = groups(&view_box, content)?.as_deref() {
        let view_box_width = convert_svg_length_to_pixels(view_box_width);
        let view_box_height = convert_svg_length_to_pixels(view_box_height);
        let (ratio_width, ratio_height) = (as_f64(view_box_width), as_f64(view_box_height));

        // Like browsers, compute a missing dimension from the aspect ratio
        // of the viewBox
        if 0.0 < ratio_width && 0.0 < ratio_height {
            match (width, height) {
                (Some(width), None) => {
                    height = Some(round_svg_pixels(as_f64(width) * ratio_height / ratio_width));
                }
                (None, Some(height)) => {
                    width = Some(round_svg_pixels(
                        as_f64(height) * ratio_width / ratio_height,
                    ));
                }
                (None, None) => {
                    width = Some(view_box_width);
                    height = Some(view_box_height);
                }
                (Some(_), Some(_)) => {}
            }
        }
    }

    Ok(width.zip(height))
}

/// The capture groups (from 1) of `pattern`'s first match in `subject`.
fn groups(pattern: &str, subject: &[u8]) -> Result<Option<Vec<Vec<u8>>>, Error> {
    let pcre = Pcre::new(pattern.as_bytes()).map_err(|e| {
        Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "Unsupported",
            e.to_string(),
            0,
        ))
    })?;
    let Some(captures) = pcre
        .captures_from(subject, 0)
        .map_err(|e| Error::new(Class::Runtime, e.0))?
    else {
        return Ok(None);
    };
    Ok(Some(
        captures
            .iter()
            .skip(1)
            .map(|group| group.map_or_else(Vec::new, |(start, end)| subject[start..end].to_vec()))
            .collect(),
    ))
}

/// `convertSvgLengthToPixels($length)`.
fn convert_svg_length_to_pixels(length: &[u8]) -> Number {
    let text = Value::String(PhpString::from(length.to_vec()));
    let value = php2rs_compatibility_tools::value::ops::to_float(&text);

    if php2rs_compatibility_tools::value::numeric::is_numeric(length) {
        let int = php2rs_compatibility_tools::value::ops::to_int(&text);
        #[expect(clippy::float_cmp, reason = "PHP's `(int) $length == $value`")]
        let whole = int_f64(int) == value;
        return if whole {
            Number::Int(int)
        } else {
            Number::Float(value)
        };
    }

    let lower = length.to_ascii_lowercase();
    let unit = &lower[lower.len().saturating_sub(2)..];
    let value = match unit {
        b"in" => value * 96.0,
        b"cm" => value * 96.0 / 2.54,
        b"mm" => value * 96.0 / 25.4,
        b"pt" => value * 96.0 / 72.0,
        b"pc" => value * 16.0,
        _ if lower.last() == Some(&b'q') => value * 96.0 / 101.6,
        _ => value,
    };

    round_svg_pixels(value)
}

/// `roundSvgPixels($value)`.
fn round_svg_pixels(value: f64) -> Number {
    let rounded = round(value, 0);

    if (value - rounded).abs() < 1e-10 {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "PHP's (int) of a rounded float"
        )]
        let int = rounded as i64;
        Number::Int(int)
    } else {
        Number::Float(value)
    }
}
