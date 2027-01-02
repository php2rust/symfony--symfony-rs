//! Port of Symfony\Component\Validator\Constraints\Video.php and
//! VideoValidator.php: a [`File`] that is a video of allowed size, pixels,
//! ratio, orientation, codec and container.
//!
//! As upstream, the video is read by the `ffprobe` binary: upstream runs
//! it with symfony/process, this port with `std::process::Command` and the
//! same arguments (a failed `ffprobe` is the corrupted-video violation).
//! `VideoValidator::validate()` needs an `ffprobe` on the `PATH`
//! (upstream's `ExecutableFinder`), else it answers with upstream's
//! `LogicException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Video.php Constraints/VideoValidator.php

use std::mem;
use std::path::{Path, PathBuf};
use std::process::Command;

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value, path};
use symfony_stopwatch::php::round;

use super::image::{as_f64, definition, int_f64, multiply, number, number_value};
use crate::constraint::{Constraint, ConstraintBase, ConstraintRef};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::file::{File, FileOptions, validate_file};
use crate::constraints::{ClassName, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The options of [`Video`] (`new Video(...)`'s named arguments), with
/// those of [`File`].
#[derive(Debug, Clone, Default)]
pub struct VideoOptions {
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
    pub allowed_codecs: Option<Vec<Value>>,
    pub allowed_containers: Option<Vec<Value>>,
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
    pub multiple_video_streams_message: Option<String>,
    pub unsupported_codec_message: Option<String>,
    pub unsupported_container_message: Option<String>,
    pub thumbnail_not_allowed_message: Option<String>,
}

/// The `Video` constraint.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's public bool properties"
)]
pub struct Video {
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
    pub allowed_codecs: Vec<Value>,
    pub allowed_containers: Vec<Value>,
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
    pub multiple_video_streams_message: String,
    pub unsupported_codec_message: String,
    pub unsupported_container_message: String,
    pub thumbnail_not_allowed_message: String,
}

impl Video {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Video";
    // the constants of `File`
    pub const NOT_FOUND_ERROR: &'static str = File::NOT_FOUND_ERROR;
    pub const NOT_READABLE_ERROR: &'static str = File::NOT_READABLE_ERROR;
    pub const EMPTY_ERROR: &'static str = File::EMPTY_ERROR;
    pub const TOO_LARGE_ERROR: &'static str = File::TOO_LARGE_ERROR;
    pub const INVALID_MIME_TYPE_ERROR: &'static str = File::INVALID_MIME_TYPE_ERROR;
    pub const INVALID_EXTENSION_ERROR: &'static str = File::INVALID_EXTENSION_ERROR;
    pub const FILENAME_TOO_LONG: &'static str = File::FILENAME_TOO_LONG;
    pub const FILENAME_INVALID_CHARACTERS: &'static str = File::FILENAME_INVALID_CHARACTERS;
    pub const SIZE_NOT_DETECTED_ERROR: &'static str = "5dab98df-43c8-481b-94f9-46a3c958285c";
    pub const TOO_WIDE_ERROR: &'static str = "9e18d6a4-aeda-4644-be8e-9e29dbfd6c4a";
    pub const TOO_NARROW_ERROR: &'static str = "b267f54b-d994-46d4-9ca6-338fc4f7962f";
    pub const TOO_HIGH_ERROR: &'static str = "44f4c411-0199-48c2-b597-df1f5944ccde";
    pub const TOO_LOW_ERROR: &'static str = "0b6bc3ce-df90-40f9-90aa-5bbb840cb481";
    pub const TOO_FEW_PIXEL_ERROR: &'static str = "510ddf98-2eda-436e-be7e-b6f107bc0e22";
    pub const TOO_MANY_PIXEL_ERROR: &'static str = "ff0a8ee8-951d-4c97-afe2-03c0d61a2a02";
    pub const RATIO_TOO_BIG_ERROR: &'static str = "5e6b9c21-d4d8-444d-9f4c-e3ff1e25a9a6";
    pub const RATIO_TOO_SMALL_ERROR: &'static str = "26985857-7447-49dc-b271-1477a76cc63c";
    pub const SQUARE_NOT_ALLOWED_ERROR: &'static str = "18500335-b868-4056-b2a2-aa2aeeb0cbdf";
    pub const LANDSCAPE_NOT_ALLOWED_ERROR: &'static str = "cbf38fbc-04c0-457a-8c29-a6f3080e415a";
    pub const PORTRAIT_NOT_ALLOWED_ERROR: &'static str = "6c3e34a8-94d5-4434-9f20-fb9c0f3ab531";
    pub const CORRUPTED_VIDEO_ERROR: &'static str = "591b9c4d-d357-425f-8672-6b187816550e";
    pub const MULTIPLE_VIDEO_STREAMS_ERROR: &'static str = "2d1b2b2e-3f37-4fdd-9a2a-8b6b77b2a6a3";
    pub const UNSUPPORTED_VIDEO_CODEC_ERROR: &'static str = "a9f2f6f7-2b5a-4f3c-b746-d3e2e9d1b2a1";
    pub const UNSUPPORTED_VIDEO_CONTAINER_ERROR: &'static str =
        "b7c9d2a4-5e1f-4aa0-8f9d-1c3e2b4a6d7e";
    pub const THUMBNAIL_NOT_ALLOWED_ERROR: &'static str = "b51c7662-cb8d-41b4-9abe-7f907911ab00";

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
        (Self::CORRUPTED_VIDEO_ERROR, "CORRUPTED_VIDEO_ERROR"),
        (
            Self::MULTIPLE_VIDEO_STREAMS_ERROR,
            "MULTIPLE_VIDEO_STREAMS_ERROR",
        ),
        (
            Self::UNSUPPORTED_VIDEO_CODEC_ERROR,
            "UNSUPPORTED_VIDEO_CODEC_ERROR",
        ),
        (
            Self::UNSUPPORTED_VIDEO_CONTAINER_ERROR,
            "UNSUPPORTED_VIDEO_CONTAINER_ERROR",
        ),
        (
            Self::THUMBNAIL_NOT_ALLOWED_ERROR,
            "THUMBNAIL_NOT_ALLOWED_ERROR",
        ),
    ];

    /// `public array $allowedCodecs`'s default.
    const ALLOWED_CODECS: &'static [&'static str] =
        &["h264", "hevc", "h265", "vp9", "av1", "mpeg4", "mpeg2video"];

    /// `public array $allowedContainers`'s default.
    const ALLOWED_CONTAINERS: &'static [&'static str] = &["mp4", "mov", "mkv", "webm", "avi"];

    /// `new Video(...)`.
    ///
    /// # Errors
    ///
    /// As `new File(...)`.
    pub fn new(options: VideoOptions) -> Result<Self, Error> {
        let mime_types_message_given = options.file.mime_types_message.is_some();
        let mut file_options = options.file;
        // `public array|string $mimeTypes = 'video/*'`
        file_options
            .mime_types
            .get_or_insert_with(|| Value::from("video/*"));
        // `public string $mimeTypesMessage = 'This file is not a valid video.'`
        file_options
            .mime_types_message
            .get_or_insert_with(|| "This file is not a valid video.".to_owned());
        let mut file = File::new(file_options)?;

        let video_wildcard = match &file.mime_types {
            Value::Array(array) => array
                .values()
                .any(|v| matches!(v, Value::String(s) if s.as_bytes() == b"video/*")),
            Value::String(s) => s.as_bytes() == b"video/*",
            _ => false,
        };
        if !video_wildcard && !mime_types_message_given {
            "The mime type of the file is invalid ({{ type }}). Allowed mime types are {{ types }}."
                .clone_into(&mut file.mime_types_message);
        }

        let msg =
            |value: Option<String>, default: &str| value.unwrap_or_else(|| default.to_owned());
        let strings = |values: &[&str]| values.iter().map(|v| Value::from(*v)).collect();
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
            allowed_codecs: options
                .allowed_codecs
                .unwrap_or_else(|| strings(Self::ALLOWED_CODECS)),
            allowed_containers: options
                .allowed_containers
                .unwrap_or_else(|| strings(Self::ALLOWED_CONTAINERS)),
            size_not_detected_message: msg(
                options.size_not_detected_message,
                "The size of the video could not be detected.",
            ),
            max_width_message: msg(
                options.max_width_message,
                "The video width is too big ({{ width }}px). Allowed maximum width is {{ max_width }}px.",
            ),
            min_width_message: msg(
                options.min_width_message,
                "The video width is too small ({{ width }}px). Minimum width expected is {{ min_width }}px.",
            ),
            max_height_message: msg(
                options.max_height_message,
                "The video height is too big ({{ height }}px). Allowed maximum height is {{ max_height }}px.",
            ),
            min_height_message: msg(
                options.min_height_message,
                "The video height is too small ({{ height }}px). Minimum height expected is {{ min_height }}px.",
            ),
            min_pixels_message: msg(
                options.min_pixels_message,
                "The video has too few pixels ({{ pixels }} pixels). Minimum amount expected is {{ min_pixels }} pixels.",
            ),
            max_pixels_message: msg(
                options.max_pixels_message,
                "The video has too many pixels ({{ pixels }} pixels). Maximum amount expected is {{ max_pixels }} pixels.",
            ),
            max_ratio_message: msg(
                options.max_ratio_message,
                "The video ratio is too big ({{ ratio }}). Allowed maximum ratio is {{ max_ratio }}.",
            ),
            min_ratio_message: msg(
                options.min_ratio_message,
                "The video ratio is too small ({{ ratio }}). Minimum ratio expected is {{ min_ratio }}.",
            ),
            allow_square_message: msg(
                options.allow_square_message,
                "The video is square ({{ width }}x{{ height }}px). Square videos are not allowed.",
            ),
            allow_landscape_message: msg(
                options.allow_landscape_message,
                "The video is landscape oriented ({{ width }}x{{ height }}px). Landscape oriented videos are not allowed.",
            ),
            allow_portrait_message: msg(
                options.allow_portrait_message,
                "The video is portrait oriented ({{ width }}x{{ height }}px). Portrait oriented videos are not allowed.",
            ),
            corrupted_message: msg(options.corrupted_message, "The video file is corrupted."),
            multiple_video_streams_message: msg(
                options.multiple_video_streams_message,
                "The video contains multiple streams. Only one stream is allowed.",
            ),
            unsupported_codec_message: msg(
                options.unsupported_codec_message,
                "Unsupported video codec \"{{ codec }}\".",
            ),
            unsupported_container_message: msg(
                options.unsupported_container_message,
                "Unsupported video container \"{{ container }}\".",
            ),
            thumbnail_not_allowed_message: msg(
                options.thumbnail_not_allowed_message,
                "The video stream is a thumbnail, not a video.",
            ),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = self.file.php_properties();
        let int = |n: Option<i64>| n.map_or(Value::Null, Value::Int);
        let list = |values: &[Value]| Value::Array((0_i64..).zip(values.iter().cloned()).collect());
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
        properties.insert("allowedCodecs", list(&self.allowed_codecs));
        properties.insert("allowedContainers", list(&self.allowed_containers));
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
            (
                "multipleVideoStreamsMessage",
                &self.multiple_video_streams_message,
            ),
            ("unsupportedCodecMessage", &self.unsupported_codec_message),
            (
                "unsupportedContainerMessage",
                &self.unsupported_container_message,
            ),
            (
                "thumbnailNotAllowedMessage",
                &self.thumbnail_not_allowed_message,
            ),
        ] {
            properties.insert(name, Value::from(message.as_str()));
        }
        properties
    }
}

impl ClassName for Video {
    const NAME: &'static str = Self::CLASS;
}

impl PhpObject for Video {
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

impl Constraint for Video {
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

/// `(new ExecutableFinder())->find('ffprobe')`: an `ffprobe` file in a
/// directory of the `PATH`; the `LogicException` that names `constraint`
/// when there is none.
pub(super) fn find_ffprobe(constraint: &str) -> Result<PathBuf, Error> {
    std::env::var_os("PATH")
        .and_then(|paths| {
            std::env::split_paths(&paths)
                .flat_map(|dir| ["ffprobe", "ffprobe.exe"].map(|name| dir.join(name)))
                .find(|file| file.is_file())
        })
        .ok_or_else(|| {
            Error::new(
                Class::Logic,
                format!("The ffprobe binary is required to use the {constraint} constraint."),
            )
        })
}

/// `ffprobe`'s JSON answer on `path`, or `None` when it fails
/// (`!$process->isSuccessful()`): the `entries` of the `streams` and the
/// format.
pub(super) fn probe(
    ffprobe: &Path,
    streams: &str,
    entries: [&str; 2],
    path: &PhpString,
) -> Option<Vec<u8>> {
    let file = path::to_path(path.as_bytes())?;
    let output = Command::new(ffprobe)
        .args(["-v", "error", "-select_streams", streams])
        .args(["-show_entries", entries[0], "-show_entries", entries[1]])
        .args(["-of", "json", "--"])
        .arg(file)
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}

/// `$array[$key]`, or `None`.
pub(super) fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Array(array) => array.get(&key.into()),
        _ => None,
    }
}

/// `strtolower((string) $value)`.
pub(super) fn lower(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

/// A number of ffprobe's JSON.
fn as_number(value: &Value) -> Number {
    match value {
        Value::Float(f) => Number::Float(*f),
        other => Number::Int(php2rs_compatibility_tools::value::ops::to_int(other)),
    }
}

/// The rotation of a stream for display, in degrees: of the first side data
/// that has one, else of the `rotate` tag.
fn rotation(stream: &Value) -> i64 {
    let side_data = match get(stream, "side_data_list") {
        Some(Value::Array(list)) => list
            .values()
            .find_map(|data| get(data, "rotation").filter(|rotation| !rotation.is_null())),
        _ => None,
    };
    side_data
        .or_else(|| get(stream, "tags").and_then(|tags| get(tags, "rotate")))
        .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
}

/// `VideoValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct VideoValidator;

impl ConstraintValidatorInterface for VideoValidator {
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
        let constraint = expect_constraint::<Video>(constraint)?;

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
            && constraint.allowed_codecs.is_empty()
            && constraint.allowed_containers.is_empty()
        {
            return Ok(());
        }

        let ffprobe = find_ffprobe("Video")?;
        let path = value.to_php_string().unwrap_or_default();
        let entries = [
            "stream=index,codec_type,codec_name,width,height:stream_side_data_list:stream_tags=rotate:stream_disposition=attached_pic",
            "format=format_name",
        ];
        let Some(output) = probe(&ffprobe, "v", entries, &path) else {
            context
                .build_violation(constraint.corrupted_message.as_str())?
                .set_code(Video::CORRUPTED_VIDEO_ERROR)
                .add_violation()?;

            return Ok(());
        };

        // json_decode($output, true) ?: []
        let meta = decode_assoc(&output, 512, false).unwrap_or(Value::Null);
        let streams: Vec<Value> = match get(&meta, "streams") {
            Some(Value::Array(streams)) => streams.values().cloned().collect(),
            _ => Vec::new(),
        };
        let has_streams = !streams.is_empty();
        let format_name = get(&meta, "format")
            .and_then(|format| get(format, "format_name"))
            .filter(|name| !name.is_null())
            .map_or_else(|| "unknown".to_owned(), lower);
        let formats: Vec<&str> = format_name.split(',').collect();

        // An attached picture, like a cover art, is a still image, not a video
        let streams: Vec<Value> = streams
            .into_iter()
            .filter(|stream| {
                !get(stream, "disposition")
                    .and_then(|disposition| get(disposition, "attached_pic"))
                    .is_some_and(Value::is_truthy)
            })
            .collect();

        if streams.is_empty() && has_streams {
            context
                .build_violation(constraint.thumbnail_not_allowed_message.as_str())?
                .set_code(Video::THUMBNAIL_NOT_ALLOWED_ERROR)
                .add_violation()?;

            return Ok(());
        }

        let first = streams.first();
        let width = first
            .and_then(|s| get(s, "width"))
            .filter(|w| w.is_truthy());
        let height = first
            .and_then(|s| get(s, "height"))
            .filter(|h| h.is_truthy());
        let (Some(width), Some(height)) = (width, height) else {
            context
                .build_violation(constraint.size_not_detected_message.as_str())?
                .set_code(Video::SIZE_NOT_DETECTED_ERROR)
                .add_violation()?;

            return Ok(());
        };
        let (mut width, mut height) = (as_number(width), as_number(height));

        // Players rotate the video for display, so validate the displayed
        // dimensions
        if first.map_or(0, rotation).abs() % 180 == 90 {
            mem::swap(&mut width, &mut height);
        }

        if streams.len() != 1 {
            context
                .build_violation(constraint.multiple_video_streams_message.as_str())?
                .set_code(Video::MULTIPLE_VIDEO_STREAMS_ERROR)
                .add_violation()?;

            return Ok(());
        }

        if !constraint.allowed_codecs.is_empty() {
            for stream in &streams {
                let codec = get(stream, "codec_name")
                    .filter(|codec| !codec.is_null())
                    .map_or_else(|| "unknown".to_owned(), lower);
                let allowed = constraint
                    .allowed_codecs
                    .iter()
                    .any(|c| matches!(c, Value::String(s) if s.as_bytes() == codec.as_bytes()));
                if !allowed {
                    context
                        .build_violation(constraint.unsupported_codec_message.as_str())?
                        .set_parameter("{{ codec }}", codec.as_str())
                        .set_code(Video::UNSUPPORTED_VIDEO_CODEC_ERROR)
                        .add_violation()?;

                    return Ok(());
                }
            }
        }

        if !constraint.allowed_containers.is_empty() {
            // array_intersect($formats, $constraint->allowedContainers)
            let common = formats.iter().any(|format| {
                constraint.allowed_containers.iter().any(|c| {
                    c.to_php_string()
                        .is_some_and(|c| c.as_bytes() == format.as_bytes())
                })
            });
            if !common {
                context
                    .build_violation(constraint.unsupported_container_message.as_str())?
                    .set_parameter("{{ container }}", formats.join(", "))
                    .set_code(Video::UNSUPPORTED_VIDEO_CONTAINER_ERROR)
                    .add_violation()?;

                return Ok(());
            }
        }

        if let Some(min_width) = constraint.min_width.filter(|w| *w != 0) {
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
                    .set_code(Video::TOO_NARROW_ERROR)
                    .add_violation()?;

                return Ok(());
            }
        }

        if let Some(max_width) = constraint.max_width.filter(|w| *w != 0) {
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
                    .set_code(Video::TOO_WIDE_ERROR)
                    .add_violation()?;

                return Ok(());
            }
        }

        if let Some(min_height) = constraint.min_height.filter(|h| *h != 0) {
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
                    .set_code(Video::TOO_LOW_ERROR)
                    .add_violation()?;

                return Ok(());
            }
        }

        if let Some(max_height) = constraint.max_height.filter(|h| *h != 0) {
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
                    .set_code(Video::TOO_HIGH_ERROR)
                    .add_violation()?;
            }
        }

        let pixels = multiply(width, height);

        if let Some(min_pixels) = constraint.min_pixels {
            if as_f64(min_pixels) < 0.0 {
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
                    .set_code(Video::TOO_FEW_PIXEL_ERROR)
                    .add_violation()?;
            }
        }

        if let Some(max_pixels) = constraint.max_pixels {
            if as_f64(max_pixels) < 0.0 {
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
                    .set_code(Video::TOO_MANY_PIXEL_ERROR)
                    .add_violation()?;
            }
        }

        let (w, h) = (as_f64(width), as_f64(height));
        let ratio = round(if h > 0.0 { w / h } else { 0.0 }, 2);

        if let Some(min_ratio) = constraint.min_ratio {
            let min_ratio = round(as_f64(min_ratio), 2);
            if ratio < min_ratio {
                context
                    .build_violation(constraint.min_ratio_message.as_str())?
                    .set_parameter("{{ ratio }}", Value::Float(ratio))
                    .set_parameter("{{ min_ratio }}", Value::Float(min_ratio))
                    .set_code(Video::RATIO_TOO_SMALL_ERROR)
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
                    .set_code(Video::RATIO_TOO_BIG_ERROR)
                    .add_violation()?;
            }
        }

        #[expect(clippy::float_cmp, reason = "PHP's `$width == $height`")]
        let square = w == h;
        if !constraint.allow_square && square {
            context
                .build_violation(constraint.allow_square_message.as_str())?
                .set_parameter("{{ width }}", number(width))
                .set_parameter("{{ height }}", number(height))
                .set_code(Video::SQUARE_NOT_ALLOWED_ERROR)
                .add_violation()?;
        }

        if !constraint.allow_landscape && w > h {
            context
                .build_violation(constraint.allow_landscape_message.as_str())?
                .set_parameter("{{ width }}", number(width))
                .set_parameter("{{ height }}", number(height))
                .set_code(Video::LANDSCAPE_NOT_ALLOWED_ERROR)
                .add_violation()?;
        }

        if !constraint.allow_portrait && w < h {
            context
                .build_violation(constraint.allow_portrait_message.as_str())?
                .set_parameter("{{ width }}", number(width))
                .set_parameter("{{ height }}", number(height))
                .set_code(Video::PORTRAIT_NOT_ALLOWED_ERROR)
                .add_violation()?;
        }

        Ok(())
    }
}

/// `(string) $number`.
pub(super) fn number_string(number: Number) -> String {
    match number {
        Number::Int(n) => n.to_string(),
        Number::Float(f) => php2rs_compatibility_tools::value::numeric::float_to_string(f),
    }
}
