//! Port of Symfony\Component\Validator\Constraints\Audio.php and
//! AudioValidator.php: a [`File`] that is an audio file of allowed
//! duration, bitrate, sample rate, channels, codec and container.
//!
//! As upstream, the file is read by the `ffprobe` binary (see
//! [`super::video`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Audio.php Constraints/AudioValidator.php

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::numeric::{Number, float_cast, int_cast, is_numeric};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_stopwatch::php::round;

use super::image::{as_f64, definition, number, number_value};
use super::video::{find_ffprobe, get, lower, number_string, probe};
use crate::constraint::{Constraint, ConstraintBase, ConstraintRef};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::file::{File, FileOptions, validate_file};
use crate::constraints::{ClassName, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The options of [`Audio`] (`new Audio(...)`'s named arguments), with
/// those of [`File`].
#[derive(Debug, Clone, Default)]
pub struct AudioOptions {
    /// The `File` options.
    pub file: FileOptions,
    pub min_duration: Option<Number>,
    pub max_duration: Option<Number>,
    pub min_bitrate: Option<i64>,
    pub max_bitrate: Option<i64>,
    pub allowed_sample_rates: Option<Vec<Value>>,
    pub min_channels: Option<i64>,
    pub max_channels: Option<i64>,
    pub allowed_codecs: Option<Vec<Value>>,
    pub allowed_containers: Option<Vec<Value>>,
    pub min_duration_message: Option<String>,
    pub max_duration_message: Option<String>,
    pub duration_not_detected_message: Option<String>,
    pub min_bitrate_message: Option<String>,
    pub max_bitrate_message: Option<String>,
    pub bitrate_not_detected_message: Option<String>,
    pub unsupported_sample_rate_message: Option<String>,
    pub sample_rate_not_detected_message: Option<String>,
    pub min_channels_message: Option<String>,
    pub max_channels_message: Option<String>,
    pub channels_not_detected_message: Option<String>,
    pub corrupted_message: Option<String>,
    pub no_audio_stream_message: Option<String>,
    pub multiple_audio_streams_message: Option<String>,
    pub unsupported_codec_message: Option<String>,
    pub unsupported_container_message: Option<String>,
}

/// The `Audio` constraint.
#[derive(Debug, Clone, PartialEq)]
pub struct Audio {
    /// The `File` properties.
    pub file: File,
    pub min_duration: Option<Number>,
    pub max_duration: Option<Number>,
    pub min_bitrate: Option<i64>,
    pub max_bitrate: Option<i64>,
    pub allowed_sample_rates: Vec<Value>,
    pub min_channels: Option<i64>,
    pub max_channels: Option<i64>,
    pub allowed_codecs: Vec<Value>,
    pub allowed_containers: Vec<Value>,
    pub min_duration_message: String,
    pub max_duration_message: String,
    pub duration_not_detected_message: String,
    pub min_bitrate_message: String,
    pub max_bitrate_message: String,
    pub bitrate_not_detected_message: String,
    pub unsupported_sample_rate_message: String,
    pub sample_rate_not_detected_message: String,
    pub min_channels_message: String,
    pub max_channels_message: String,
    pub channels_not_detected_message: String,
    pub corrupted_message: String,
    pub no_audio_stream_message: String,
    pub multiple_audio_streams_message: String,
    pub unsupported_codec_message: String,
    pub unsupported_container_message: String,
}

impl Audio {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Audio";
    // the constants of `File`
    pub const NOT_FOUND_ERROR: &'static str = File::NOT_FOUND_ERROR;
    pub const NOT_READABLE_ERROR: &'static str = File::NOT_READABLE_ERROR;
    pub const EMPTY_ERROR: &'static str = File::EMPTY_ERROR;
    pub const TOO_LARGE_ERROR: &'static str = File::TOO_LARGE_ERROR;
    pub const INVALID_MIME_TYPE_ERROR: &'static str = File::INVALID_MIME_TYPE_ERROR;
    pub const INVALID_EXTENSION_ERROR: &'static str = File::INVALID_EXTENSION_ERROR;
    pub const FILENAME_TOO_LONG: &'static str = File::FILENAME_TOO_LONG;
    pub const FILENAME_INVALID_CHARACTERS: &'static str = File::FILENAME_INVALID_CHARACTERS;
    pub const TOO_SHORT_ERROR: &'static str = "11e7e70a-6089-45e6-8eb8-3b2f4792b1d3";
    pub const TOO_LONG_ERROR: &'static str = "97dc38c7-5c32-45b8-9b23-fe5fe1aee198";
    pub const DURATION_NOT_DETECTED_ERROR: &'static str = "9a8ef5ad-0c69-4910-8766-28616cc028a5";
    pub const BITRATE_TOO_LOW_ERROR: &'static str = "643a4c5e-10b7-45e5-ab48-38eacc963652";
    pub const BITRATE_TOO_HIGH_ERROR: &'static str = "cfcc037f-a511-4da3-afe2-3e9ed3057b44";
    pub const BITRATE_NOT_DETECTED_ERROR: &'static str = "90b7db23-8066-492c-b504-2d386f3a9df0";
    pub const UNSUPPORTED_SAMPLE_RATE_ERROR: &'static str = "746687e3-637f-4296-adf9-9f248eca8136";
    pub const SAMPLE_RATE_NOT_DETECTED_ERROR: &'static str = "9fe91334-6582-4f95-a81b-58ddbaf745b4";
    pub const TOO_FEW_CHANNELS_ERROR: &'static str = "784c376d-20ee-4971-b56c-aea47042ee73";
    pub const TOO_MANY_CHANNELS_ERROR: &'static str = "cf035c98-345e-42d4-b04b-86af800eb468";
    pub const CHANNELS_NOT_DETECTED_ERROR: &'static str = "c26884dc-5df4-4d19-b287-9804ddb05f2a";
    pub const CORRUPTED_AUDIO_ERROR: &'static str = "e68a0630-9e50-4939-ae76-21b59b9a05ed";
    pub const NO_AUDIO_STREAM_ERROR: &'static str = "3cef56df-a50c-4594-a342-3a4132ae1864";
    pub const MULTIPLE_AUDIO_STREAMS_ERROR: &'static str = "296d9a45-2aac-4e3f-bf67-f81881f6f647";
    pub const UNSUPPORTED_AUDIO_CODEC_ERROR: &'static str = "96cd7ea0-7556-4477-a510-62747e2feabd";
    pub const UNSUPPORTED_AUDIO_CONTAINER_ERROR: &'static str =
        "b6fd945f-4484-4cb0-9c8e-d4dbaa1dfec3";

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
        (Self::TOO_SHORT_ERROR, "TOO_SHORT_ERROR"),
        (Self::TOO_LONG_ERROR, "TOO_LONG_ERROR"),
        (
            Self::DURATION_NOT_DETECTED_ERROR,
            "DURATION_NOT_DETECTED_ERROR",
        ),
        (Self::BITRATE_TOO_LOW_ERROR, "BITRATE_TOO_LOW_ERROR"),
        (Self::BITRATE_TOO_HIGH_ERROR, "BITRATE_TOO_HIGH_ERROR"),
        (
            Self::BITRATE_NOT_DETECTED_ERROR,
            "BITRATE_NOT_DETECTED_ERROR",
        ),
        (
            Self::UNSUPPORTED_SAMPLE_RATE_ERROR,
            "UNSUPPORTED_SAMPLE_RATE_ERROR",
        ),
        (
            Self::SAMPLE_RATE_NOT_DETECTED_ERROR,
            "SAMPLE_RATE_NOT_DETECTED_ERROR",
        ),
        (Self::TOO_FEW_CHANNELS_ERROR, "TOO_FEW_CHANNELS_ERROR"),
        (Self::TOO_MANY_CHANNELS_ERROR, "TOO_MANY_CHANNELS_ERROR"),
        (
            Self::CHANNELS_NOT_DETECTED_ERROR,
            "CHANNELS_NOT_DETECTED_ERROR",
        ),
        (Self::CORRUPTED_AUDIO_ERROR, "CORRUPTED_AUDIO_ERROR"),
        (Self::NO_AUDIO_STREAM_ERROR, "NO_AUDIO_STREAM_ERROR"),
        (
            Self::MULTIPLE_AUDIO_STREAMS_ERROR,
            "MULTIPLE_AUDIO_STREAMS_ERROR",
        ),
        (
            Self::UNSUPPORTED_AUDIO_CODEC_ERROR,
            "UNSUPPORTED_AUDIO_CODEC_ERROR",
        ),
        (
            Self::UNSUPPORTED_AUDIO_CONTAINER_ERROR,
            "UNSUPPORTED_AUDIO_CONTAINER_ERROR",
        ),
    ];

    /// `new Audio(...)`.
    ///
    /// # Errors
    ///
    /// As `new File(...)`.
    pub fn new(options: AudioOptions) -> Result<Self, Error> {
        let mime_types_message_given = options.file.mime_types_message.is_some();
        let mut file_options = options.file;
        // `public array|string $mimeTypes = 'audio/*'`
        file_options
            .mime_types
            .get_or_insert_with(|| Value::from("audio/*"));
        // `public string $mimeTypesMessage = 'This file is not a valid audio file.'`
        file_options
            .mime_types_message
            .get_or_insert_with(|| "This file is not a valid audio file.".to_owned());
        let mut file = File::new(file_options)?;

        let audio_wildcard = match &file.mime_types {
            Value::Array(array) => array
                .values()
                .any(|v| matches!(v, Value::String(s) if s.as_bytes() == b"audio/*")),
            Value::String(s) => s.as_bytes() == b"audio/*",
            _ => false,
        };
        if !audio_wildcard && !mime_types_message_given {
            "The mime type of the file is invalid ({{ type }}). Allowed mime types are {{ types }}."
                .clone_into(&mut file.mime_types_message);
        }

        let msg =
            |value: Option<String>, default: &str| value.unwrap_or_else(|| default.to_owned());
        Ok(Self {
            file,
            min_duration: options.min_duration,
            max_duration: options.max_duration,
            min_bitrate: options.min_bitrate,
            max_bitrate: options.max_bitrate,
            allowed_sample_rates: options.allowed_sample_rates.unwrap_or_default(),
            min_channels: options.min_channels,
            max_channels: options.max_channels,
            allowed_codecs: options.allowed_codecs.unwrap_or_default(),
            allowed_containers: options.allowed_containers.unwrap_or_default(),
            min_duration_message: msg(
                options.min_duration_message,
                "The audio is too short ({{ duration }} seconds). Minimum duration expected is {{ min_duration }} seconds.",
            ),
            max_duration_message: msg(
                options.max_duration_message,
                "The audio is too long ({{ duration }} seconds). Allowed maximum duration is {{ max_duration }} seconds.",
            ),
            duration_not_detected_message: msg(
                options.duration_not_detected_message,
                "The duration of the audio could not be detected.",
            ),
            min_bitrate_message: msg(
                options.min_bitrate_message,
                "The audio bitrate is too low ({{ bitrate }} bps). Minimum bitrate expected is {{ min_bitrate }} bps.",
            ),
            max_bitrate_message: msg(
                options.max_bitrate_message,
                "The audio bitrate is too high ({{ bitrate }} bps). Allowed maximum bitrate is {{ max_bitrate }} bps.",
            ),
            bitrate_not_detected_message: msg(
                options.bitrate_not_detected_message,
                "The bitrate of the audio could not be detected.",
            ),
            unsupported_sample_rate_message: msg(
                options.unsupported_sample_rate_message,
                "Unsupported audio sample rate ({{ sample_rate }} Hz).",
            ),
            sample_rate_not_detected_message: msg(
                options.sample_rate_not_detected_message,
                "The sample rate of the audio could not be detected.",
            ),
            min_channels_message: msg(
                options.min_channels_message,
                "The audio has too few channels ({{ channels }}). Minimum amount expected is {{ min_channels }}.",
            ),
            max_channels_message: msg(
                options.max_channels_message,
                "The audio has too many channels ({{ channels }}). Maximum amount expected is {{ max_channels }}.",
            ),
            channels_not_detected_message: msg(
                options.channels_not_detected_message,
                "The number of audio channels could not be detected.",
            ),
            corrupted_message: msg(options.corrupted_message, "The audio file is corrupted."),
            no_audio_stream_message: msg(
                options.no_audio_stream_message,
                "The file does not contain any audio stream.",
            ),
            multiple_audio_streams_message: msg(
                options.multiple_audio_streams_message,
                "The audio contains multiple streams. Only one stream is allowed.",
            ),
            unsupported_codec_message: msg(
                options.unsupported_codec_message,
                "Unsupported audio codec \"{{ codec }}\".",
            ),
            unsupported_container_message: msg(
                options.unsupported_container_message,
                "Unsupported audio container \"{{ container }}\".",
            ),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = self.file.php_properties();
        let int = |n: Option<i64>| n.map_or(Value::Null, Value::Int);
        let list = |values: &[Value]| Value::Array((0_i64..).zip(values.iter().cloned()).collect());
        properties.insert("minDuration", number_value(self.min_duration));
        properties.insert("maxDuration", number_value(self.max_duration));
        properties.insert("minBitrate", int(self.min_bitrate));
        properties.insert("maxBitrate", int(self.max_bitrate));
        properties.insert("allowedSampleRates", list(&self.allowed_sample_rates));
        properties.insert("minChannels", int(self.min_channels));
        properties.insert("maxChannels", int(self.max_channels));
        properties.insert("allowedCodecs", list(&self.allowed_codecs));
        properties.insert("allowedContainers", list(&self.allowed_containers));
        for (name, message) in [
            ("minDurationMessage", &self.min_duration_message),
            ("maxDurationMessage", &self.max_duration_message),
            (
                "durationNotDetectedMessage",
                &self.duration_not_detected_message,
            ),
            ("minBitrateMessage", &self.min_bitrate_message),
            ("maxBitrateMessage", &self.max_bitrate_message),
            (
                "bitrateNotDetectedMessage",
                &self.bitrate_not_detected_message,
            ),
            (
                "unsupportedSampleRateMessage",
                &self.unsupported_sample_rate_message,
            ),
            (
                "sampleRateNotDetectedMessage",
                &self.sample_rate_not_detected_message,
            ),
            ("minChannelsMessage", &self.min_channels_message),
            ("maxChannelsMessage", &self.max_channels_message),
            (
                "channelsNotDetectedMessage",
                &self.channels_not_detected_message,
            ),
            ("corruptedMessage", &self.corrupted_message),
            ("noAudioStreamMessage", &self.no_audio_stream_message),
            (
                "multipleAudioStreamsMessage",
                &self.multiple_audio_streams_message,
            ),
            ("unsupportedCodecMessage", &self.unsupported_codec_message),
            (
                "unsupportedContainerMessage",
                &self.unsupported_container_message,
            ),
        ] {
            properties.insert(name, Value::from(message.as_str()));
        }
        properties
    }

    /// Whether a check needs `ffprobe`.
    const fn has_audio_checks(&self) -> bool {
        self.min_duration.is_some()
            || self.max_duration.is_some()
            || self.min_bitrate.is_some()
            || self.max_bitrate.is_some()
            || self.min_channels.is_some()
            || self.max_channels.is_some()
            || !self.allowed_sample_rates.is_empty()
            || !self.allowed_codecs.is_empty()
            || !self.allowed_containers.is_empty()
    }

    /// The `ConstraintDefinitionException` for a limit that no file can
    /// have.
    fn check_limits(&self) -> Result<(), Error> {
        let int = |n: Option<i64>| n.map(Number::Int);
        for (limit, zero_is_valid, name) in [
            (self.min_duration, true, "minimum duration"),
            (self.max_duration, false, "maximum duration"),
            (int(self.min_bitrate), true, "minimum bitrate"),
            (int(self.max_bitrate), false, "maximum bitrate"),
            (int(self.min_channels), true, "minimum amount of channels"),
            (int(self.max_channels), false, "maximum amount of channels"),
        ] {
            if let Some(limit) = limit
                && (as_f64(limit) < 0.0 || !zero_is_valid && as_f64(limit) == 0.0)
            {
                return Err(definition(format!(
                    "\"{}\" is not a valid {name}.",
                    number_string(limit)
                )));
            }
        }
        Ok(())
    }
}

impl ClassName for Audio {
    const NAME: &'static str = Self::CLASS;
}

impl PhpObject for Audio {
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

impl Constraint for Audio {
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

/// `$array[$key] ?? null` when it `is_numeric()`.
fn numeric<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    value
        .and_then(|value| get(value, key))
        .filter(|value| match value {
            Value::Int(_) | Value::Float(_) => true,
            Value::String(text) => is_numeric(text.as_bytes()),
            _ => false,
        })
}

/// `array_map('strtolower', $names)`.
fn lower_all(names: &[Value]) -> Vec<String> {
    names.iter().map(lower).collect()
}

/// `AudioValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioValidator;

impl ConstraintValidatorInterface for AudioValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Audio>(constraint)?;

        let violations = context.get_violations().count();

        validate_file(value, &constraint.file, context)?;

        let failed = context.get_violations().count() != violations;

        if failed || value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !constraint.has_audio_checks() {
            return Ok(());
        }
        constraint.check_limits()?;

        let ffprobe = find_ffprobe("Audio")?;
        let path = value.to_php_string().unwrap_or_default();
        let entries = [
            "stream=index,codec_name,sample_rate,channels,bit_rate,duration",
            "format=format_name,duration,bit_rate",
        ];
        let Some(output) = probe(&ffprobe, "a", entries, &path) else {
            return violation(
                context,
                &constraint.corrupted_message,
                &[],
                Audio::CORRUPTED_AUDIO_ERROR,
            );
        };

        // json_decode($process->getOutput(), true) ?: []
        let meta = decode_assoc(&output, 512, false).unwrap_or(Value::Null);
        let streams: Vec<&Value> = match get(&meta, "streams") {
            Some(Value::Array(streams)) => streams.values().collect(),
            _ => Vec::new(),
        };

        let stream = match streams.as_slice() {
            [] => {
                return violation(
                    context,
                    &constraint.no_audio_stream_message,
                    &[],
                    Audio::NO_AUDIO_STREAM_ERROR,
                );
            }
            [stream] => *stream,
            _ => {
                return violation(
                    context,
                    &constraint.multiple_audio_streams_message,
                    &[],
                    Audio::MULTIPLE_AUDIO_STREAMS_ERROR,
                );
            }
        };
        let format = get(&meta, "format");

        if let Some((message, parameter, name, code)) = unsupported(constraint, stream, format) {
            return violation(
                context,
                message,
                &[(parameter, Value::from(name.as_str()))],
                code,
            );
        }

        // The checks below accumulate: a file may violate several bounds at
        // once.
        check_duration(constraint, stream, format, context)?;
        check_bitrate(constraint, stream, format, context)?;
        check_sample_rate(constraint, stream, context)?;
        check_channels(constraint, stream, context)
    }
}

/// `buildViolation($message)` with its parameters and code.
fn violation(
    context: &mut ExecutionContext,
    message: &str,
    parameters: &[(&str, Value)],
    code: &str,
) -> Result<(), Error> {
    let mut builder = context.build_violation(message)?;
    for (name, value) in parameters {
        builder = builder.set_parameter(name, value.clone());
    }
    builder.set_code(code).add_violation()
}

/// The codec or the container that is not allowed: the message, its
/// parameter and that parameter's value, the code.
fn unsupported<'a>(
    constraint: &'a Audio,
    stream: &Value,
    format: Option<&Value>,
) -> Option<(&'a str, &'static str, String, &'static str)> {
    let name = |value: Option<&Value>| {
        value
            .filter(|value| !value.is_null())
            .map_or_else(|| "unknown".to_owned(), lower)
    };

    if !constraint.allowed_codecs.is_empty() {
        let codec = name(get(stream, "codec_name"));
        if !lower_all(&constraint.allowed_codecs).contains(&codec) {
            return Some((
                &constraint.unsupported_codec_message,
                "{{ codec }}",
                codec,
                Audio::UNSUPPORTED_AUDIO_CODEC_ERROR,
            ));
        }
    }

    if !constraint.allowed_containers.is_empty() {
        let names = name(format.and_then(|format| get(format, "format_name")));
        let allowed = lower_all(&constraint.allowed_containers);
        if !names.split(',').any(|c| allowed.iter().any(|a| a == c)) {
            return Some((
                &constraint.unsupported_container_message,
                "{{ container }}",
                names.split(',').next().unwrap_or_default().to_owned(),
                Audio::UNSUPPORTED_AUDIO_CONTAINER_ERROR,
            ));
        }
    }
    None
}

fn check_duration(
    constraint: &Audio,
    stream: &Value,
    format: Option<&Value>,
    context: &mut ExecutionContext,
) -> Result<(), Error> {
    if constraint.min_duration.is_none() && constraint.max_duration.is_none() {
        return Ok(());
    }
    let Some(duration) = numeric(format, "duration").or_else(|| numeric(Some(stream), "duration"))
    else {
        return violation(
            context,
            &constraint.duration_not_detected_message,
            &[],
            Audio::DURATION_NOT_DETECTED_ERROR,
        );
    };
    let duration = round(float_cast(duration), 2);

    if let Some(min) = constraint
        .min_duration
        .filter(|min| duration < as_f64(*min))
    {
        violation(
            context,
            &constraint.min_duration_message,
            &[
                ("{{ duration }}", Value::Float(duration)),
                ("{{ min_duration }}", number(min)),
            ],
            Audio::TOO_SHORT_ERROR,
        )?;
    }

    if let Some(max) = constraint
        .max_duration
        .filter(|max| duration > as_f64(*max))
    {
        violation(
            context,
            &constraint.max_duration_message,
            &[
                ("{{ duration }}", Value::Float(duration)),
                ("{{ max_duration }}", number(max)),
            ],
            Audio::TOO_LONG_ERROR,
        )?;
    }
    Ok(())
}

fn check_bitrate(
    constraint: &Audio,
    stream: &Value,
    format: Option<&Value>,
    context: &mut ExecutionContext,
) -> Result<(), Error> {
    if constraint.min_bitrate.is_none() && constraint.max_bitrate.is_none() {
        return Ok(());
    }
    let Some(bitrate) = numeric(Some(stream), "bit_rate").or_else(|| numeric(format, "bit_rate"))
    else {
        return violation(
            context,
            &constraint.bitrate_not_detected_message,
            &[],
            Audio::BITRATE_NOT_DETECTED_ERROR,
        );
    };
    let bitrate = int_cast(bitrate);

    if let Some(min) = constraint.min_bitrate.filter(|min| bitrate < *min) {
        violation(
            context,
            &constraint.min_bitrate_message,
            &[
                ("{{ bitrate }}", Value::Int(bitrate)),
                ("{{ min_bitrate }}", Value::Int(min)),
            ],
            Audio::BITRATE_TOO_LOW_ERROR,
        )?;
    }

    if let Some(max) = constraint.max_bitrate.filter(|max| bitrate > *max) {
        violation(
            context,
            &constraint.max_bitrate_message,
            &[
                ("{{ bitrate }}", Value::Int(bitrate)),
                ("{{ max_bitrate }}", Value::Int(max)),
            ],
            Audio::BITRATE_TOO_HIGH_ERROR,
        )?;
    }
    Ok(())
}

fn check_sample_rate(
    constraint: &Audio,
    stream: &Value,
    context: &mut ExecutionContext,
) -> Result<(), Error> {
    if constraint.allowed_sample_rates.is_empty() {
        return Ok(());
    }
    let Some(sample_rate) = numeric(Some(stream), "sample_rate") else {
        return violation(
            context,
            &constraint.sample_rate_not_detected_message,
            &[],
            Audio::SAMPLE_RATE_NOT_DETECTED_ERROR,
        );
    };
    let sample_rate = int_cast(sample_rate);

    // in_array(..., true)
    let allowed = constraint
        .allowed_sample_rates
        .iter()
        .any(|allowed| matches!(allowed, Value::Int(allowed) if *allowed == sample_rate));
    if !allowed {
        violation(
            context,
            &constraint.unsupported_sample_rate_message,
            &[("{{ sample_rate }}", Value::Int(sample_rate))],
            Audio::UNSUPPORTED_SAMPLE_RATE_ERROR,
        )?;
    }
    Ok(())
}

fn check_channels(
    constraint: &Audio,
    stream: &Value,
    context: &mut ExecutionContext,
) -> Result<(), Error> {
    if constraint.min_channels.is_none() && constraint.max_channels.is_none() {
        return Ok(());
    }
    let Some(channels) = numeric(Some(stream), "channels") else {
        return violation(
            context,
            &constraint.channels_not_detected_message,
            &[],
            Audio::CHANNELS_NOT_DETECTED_ERROR,
        );
    };
    let channels = int_cast(channels);

    if let Some(min) = constraint.min_channels.filter(|min| channels < *min) {
        violation(
            context,
            &constraint.min_channels_message,
            &[
                ("{{ channels }}", Value::Int(channels)),
                ("{{ min_channels }}", Value::Int(min)),
            ],
            Audio::TOO_FEW_CHANNELS_ERROR,
        )?;
    }

    if let Some(max) = constraint.max_channels.filter(|max| channels > *max) {
        violation(
            context,
            &constraint.max_channels_message,
            &[
                ("{{ channels }}", Value::Int(channels)),
                ("{{ max_channels }}", Value::Int(max)),
            ],
            Audio::TOO_MANY_CHANNELS_ERROR,
        )?;
    }
    Ok(())
}
