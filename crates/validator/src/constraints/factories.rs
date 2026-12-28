//! The built-in constraint classes for `new $class(...$arguments)`
//! ([`super::arguments`]): each constructor's parameters, as upstream
//! declares them, and how the bound arguments become the Rust
//! constructor's options.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::ConstraintRef;
use crate::constraints::arguments::{Bound, Factory, Signature, call_object, is_callable_object};
use crate::constraints::callback::CallbackTarget;
use crate::constraints::choice::ChoiceCallback;
use crate::constraints::collection::Field;
use crate::constraints::expression::ExpressionSource;
use crate::constraints::length::CountUnit;
use crate::constraints::{
    Names, all, at_least_one_of, audio, auto_mapping, bic, blank, callback, card_scheme, cascade,
    charset, choice, cidr, collection, comparisons, count, country, cron, css_color, currency,
    date, date_time, divisible_by, email, existence, expression, expression_syntax, file, hostname,
    iban, image, ip, is_false, is_null, is_true, isbn, isin, issn, json, language, length, locale,
    luhn, mac_address, no_suspicious_characters, not_blank, not_compromised_password, not_null,
    password_strength, range, regex, sequentially, time, timezone, traverse, type_constraint, ulid,
    unique, url, uuid, valid, video, week, when, word_count, xml, yaml,
};
use crate::exception::{Class, Error};

const NS: &str = "Symfony\\Component\\Validator\\Constraints\\";

fn shared(constraint: impl crate::Constraint) -> ConstraintRef {
    Arc::new(constraint)
}

/// `string|callable|null $callback` of `Callback` and `Choice`: a name,
/// `[$classOrObject, $method]`, or `null`.
fn callable(bound: &mut Bound, name: &str) -> Result<Option<(Option<Value>, String)>, Error> {
    match bound.take(name) {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some((None, s.to_string_lossy().into_owned()))),
        Value::Array(array) if array.len() == 2 => {
            let mut values = array.values();
            let target = values.next().cloned().unwrap_or_default();
            let method = values
                .next()
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            Ok(Some((Some(target), method)))
        }
        value => Err(Error::new(
            Class::InvalidArgument,
            format!(
                "A \"{}\" value is not a callable this port can build from arguments.",
                value.debug_type()
            ),
        )),
    }
}

/// The named arguments of `File` (and of `Image` and `Video`, which
/// extend it), but the `options` array.
pub(crate) fn file_options(b: &mut Bound) -> Result<file::FileOptions, Error> {
    let given = |value: Value| (!value.is_null()).then_some(value);
    Ok(file::FileOptions {
        max_size: given(b.take("maxSize")),
        binary_format: b.bool("binaryFormat")?,
        mime_types: given(b.take("mimeTypes")),
        filename_max_length: b.int("filenameMaxLength")?,
        not_found_message: b.string("notFoundMessage")?,
        not_readable_message: b.string("notReadableMessage")?,
        max_size_message: b.string("maxSizeMessage")?,
        mime_types_message: b.string("mimeTypesMessage")?,
        disallow_empty_message: b.string("disallowEmptyMessage")?,
        filename_too_long_message: b.string("filenameTooLongMessage")?,
        upload_ini_size_error_message: b.string("uploadIniSizeErrorMessage")?,
        upload_form_size_error_message: b.string("uploadFormSizeErrorMessage")?,
        upload_partial_error_message: b.string("uploadPartialErrorMessage")?,
        upload_no_file_error_message: b.string("uploadNoFileErrorMessage")?,
        upload_no_tmp_dir_error_message: b.string("uploadNoTmpDirErrorMessage")?,
        upload_cant_write_error_message: b.string("uploadCantWriteErrorMessage")?,
        upload_extension_error_message: b.string("uploadExtensionErrorMessage")?,
        upload_error_message: b.string("uploadErrorMessage")?,
        extensions: given(b.take("extensions")),
        extensions_message: b.string("extensionsMessage")?,
        filename_charset: b.string("filenameCharset")?,
        filename_count_unit: b.string("filenameCountUnit")?,
        filename_charset_message: b.string("filenameCharsetMessage")?,
        common: b.common()?,
    })
}

/// The `string|array` names of `Type`.
fn names(value: &Value) -> Option<Names> {
    match value {
        Value::Null => None,
        Value::Array(array) => Some(Names::Many(
            array
                .values()
                .map(|v| {
                    v.to_php_string()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
                })
                .collect(),
        )),
        other => Some(Names::One(
            other
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
        )),
    }
}

macro_rules! factory {
    ($class:literal, [$($param:literal),* $(,)?], $required:expr, $build:expr) => {
        Factory {
            signature: Signature {
                class: concat!("Symfony\\Component\\Validator\\Constraints\\", $class),
                parameters: &[$($param),*],
                required: $required,
            },
            build: Arc::new($build),
        }
    };
}

/// A constraint whose only own option is its message:
/// `__construct(?array $options, ?string $message, ?array $groups, mixed $payload)`.
macro_rules! message_only {
    ($class:literal, $type:path) => {
        factory!(
            $class,
            ["options", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let message = b.string("message")?;
                Ok(shared(<$type>::new(message.as_deref(), b.common()?)))
            }
        )
    };
}

/// A comparison constraint:
/// `__construct(mixed $value, ?string $propertyPath, ?string $message, ?array $groups, mixed $payload)`.
macro_rules! comparison {
    ($class:literal, $type:path) => {
        factory!(
            $class,
            ["value", "propertyPath", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                Ok(shared(<$type>::new(
                    crate::constraints::abstract_comparison::ComparisonOptions {
                        value: b.take("value"),
                        property_path: b.string("propertyPath")?,
                        message: b.string("message")?,
                        common: b.common()?,
                    },
                )?))
            }
        )
    };
}

/// A constraint that compares with zero:
/// `__construct(?array $options, ?string $message, ?array $groups, mixed $payload)`.
macro_rules! zero_comparison {
    ($class:literal, $type:path) => {
        factory!(
            $class,
            ["options", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(<$type>::new(
                    crate::constraints::abstract_comparison::ZeroComparisonOptions {
                        message: b.string("message")?,
                        common: b.common()?,
                    },
                )))
            }
        )
    };
}

/// The factory of the built-in constraint class `class` (a fully
/// qualified name, case-insensitive), if this port has it.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per constraint class, as upstream declares them"
)]
pub fn built_in(class: &str) -> Option<Factory> {
    let short = class
        .get(..NS.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(NS))
        .map(|_| &class[NS.len()..])?
        .to_ascii_lowercase();
    Some(match short.as_str() {
        "all" => factory!(
            "All",
            ["constraints", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                Ok(shared(all::All::new(constraints, b.common()?)?))
            }
        ),
        "atleastoneof" => factory!(
            "AtLeastOneOf",
            [
                "constraints",
                "groups",
                "payload",
                "message",
                "messageCollection",
                "includeInternalMessages"
            ],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                let options = at_least_one_of::AtLeastOneOfOptions {
                    common: b.common()?,
                    message: b.string("message")?,
                    message_collection: b.string("messageCollection")?,
                    include_internal_messages: b.bool("includeInternalMessages")?,
                };
                Ok(shared(at_least_one_of::AtLeastOneOf::new(
                    constraints,
                    options,
                )?))
            }
        ),
        "callback" => factory!(
            "Callback",
            ["callback", "groups", "payload", "message"],
            0,
            |b: &mut Bound| {
                let target = match callable(b, "callback")? {
                    None => CallbackTarget::None,
                    Some((None, name)) => CallbackTarget::Method(name),
                    Some((Some(target), method)) => CallbackTarget::Array(target, method),
                };
                let common = b.common()?;
                Ok(shared(
                    callback::Callback::new(target, common).with_message(b.string("message")?),
                ))
            }
        ),
        "choice" => factory!(
            "Choice",
            [
                "options",
                "choices",
                "callback",
                "multiple",
                "strict",
                "min",
                "max",
                "message",
                "multipleMessage",
                "minMessage",
                "maxMessage",
                "groups",
                "payload",
                "match"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("array|string|null")?;
                let choices = b.array("choices")?;
                let callback = match callable(b, "callback")? {
                    None => ChoiceCallback::None,
                    Some((None, name)) => ChoiceCallback::Name(name),
                    Some((Some(target), method)) => ChoiceCallback::Array(target, method),
                };
                Ok(shared(choice::Choice::new(choice::ChoiceOptions {
                    choices,
                    callback,
                    multiple: b.bool("multiple")?,
                    strict: b.bool("strict")?,
                    min: b.int("min")?,
                    max: b.int("max")?,
                    message: b.string("message")?,
                    multiple_message: b.string("multipleMessage")?,
                    min_message: b.string("minMessage")?,
                    max_message: b.string("maxMessage")?,
                    common: b.common()?,
                    r#match: b.bool("match")?,
                })))
            }
        ),
        "collection" => factory!(
            "Collection",
            [
                "fields",
                "groups",
                "payload",
                "allowExtraFields",
                "allowMissingFields",
                "extraFieldsMessage",
                "missingFieldsMessage"
            ],
            0,
            |b: &mut Bound| {
                let fields = b.array("fields")?.map(|fields| {
                    fields
                        .iter()
                        .map(|(key, value)| {
                            let field = match value {
                                Value::Null => Field::Null,
                                Value::Array(_) => {
                                    Field::List(super::arguments::nested(value.clone()))
                                }
                                other => Field::One(super::arguments::nested_one(other.clone())),
                            };
                            (key.clone(), field)
                        })
                        .collect()
                });
                let common = b.common()?;
                Ok(shared(collection::Collection::new(
                    fields,
                    collection::CollectionOptions {
                        allow_extra_fields: b.bool("allowExtraFields")?,
                        allow_missing_fields: b.bool("allowMissingFields")?,
                        extra_fields_message: b.string("extraFieldsMessage")?,
                        missing_fields_message: b.string("missingFieldsMessage")?,
                        common,
                    },
                )?))
            }
        ),
        "email" => factory!(
            "Email",
            [
                "options",
                "message",
                "mode",
                "normalizer",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(email::Email::new(email::EmailOptions {
                    message: b.string("message")?,
                    mode: b.string("mode")?,
                    normalizer: b.normalizer()?,
                    common: b.common()?,
                })?))
            }
        ),
        "expression" => factory!(
            "Expression",
            [
                "expression",
                "message",
                "values",
                "groups",
                "payload",
                "options",
                "negate"
            ],
            1,
            |b: &mut Bound| {
                let expression = b.php_string("expression")?.map(ExpressionSource::String);
                let message = b.string("message")?;
                let values = b.array("values")?;
                let common = b.common()?;
                b.no_options("?array")?;
                Ok(shared(expression::Expression::new(
                    expression::ExpressionOptions {
                        expression,
                        message,
                        values,
                        negate: b.bool("negate")?,
                        common,
                    },
                )?))
            }
        ),
        "istrue" => factory!(
            "IsTrue",
            ["options", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let message = b.string("message")?;
                Ok(shared(is_true::IsTrue::new(
                    message.as_deref(),
                    b.common()?,
                )))
            }
        ),
        "length" => factory!(
            "Length",
            [
                "exactly",
                "min",
                "max",
                "charset",
                "normalizer",
                "countUnit",
                "exactMessage",
                "minMessage",
                "maxMessage",
                "charsetMessage",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                let exactly = b.int("exactly")?;
                let min = b.int("min")?;
                let max = b.int("max")?;
                let charset = b.string("charset")?;
                let normalizer = b.normalizer()?;
                let count_unit = b
                    .string("countUnit")?
                    .map(|unit| CountUnit::from_name(&unit))
                    .transpose()?;
                Ok(shared(length::Length::new(length::LengthOptions {
                    exactly,
                    min,
                    max,
                    charset,
                    normalizer,
                    count_unit,
                    exact_message: b.string("exactMessage")?,
                    min_message: b.string("minMessage")?,
                    max_message: b.string("maxMessage")?,
                    charset_message: b.string("charsetMessage")?,
                    common: b.common()?,
                })?))
            }
        ),
        "nosuspiciouscharacters" => factory!(
            "NoSuspiciousCharacters",
            [
                "options",
                "restrictionLevelMessage",
                "invisibleMessage",
                "mixedNumbersMessage",
                "hiddenOverlayMessage",
                "checks",
                "restrictionLevel",
                "locales",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(
                    no_suspicious_characters::NoSuspiciousCharacters::new(
                        no_suspicious_characters::NoSuspiciousCharactersOptions {
                            restriction_level_message: b.string("restrictionLevelMessage")?,
                            invisible_message: b.string("invisibleMessage")?,
                            mixed_numbers_message: b.string("mixedNumbersMessage")?,
                            hidden_overlay_message: b.string("hiddenOverlayMessage")?,
                            checks: b.int("checks")?,
                            restriction_level: b.int("restrictionLevel")?,
                            locales: b.array("locales")?,
                            common: b.common()?,
                        },
                    ),
                ))
            }
        ),
        "notblank" => factory!(
            "NotBlank",
            [
                "options",
                "message",
                "allowNull",
                "normalizer",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(not_blank::NotBlank::new(
                    not_blank::NotBlankOptions {
                        message: b.string("message")?,
                        allow_null: b.bool("allowNull")?,
                        normalizer: b.normalizer()?,
                        common: b.common()?,
                    },
                )))
            }
        ),
        "notcompromisedpassword" => factory!(
            "NotCompromisedPassword",
            [
                "options",
                "message",
                "threshold",
                "skipOnError",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(
                    not_compromised_password::NotCompromisedPassword::new(
                        not_compromised_password::NotCompromisedPasswordOptions {
                            message: b.string("message")?,
                            threshold: b.int("threshold")?,
                            skip_on_error: b.bool("skipOnError")?,
                            common: b.common()?,
                        },
                    ),
                ))
            }
        ),
        "notnull" => factory!(
            "NotNull",
            ["options", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let message = b.string("message")?;
                Ok(shared(not_null::NotNull::new(
                    message.as_deref(),
                    b.common()?,
                )))
            }
        ),
        "optional" => factory!(
            "Optional",
            ["constraints", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                Ok(shared(existence::Optional::new(constraints, b.common()?)?))
            }
        ),
        "passwordstrength" => factory!(
            "PasswordStrength",
            ["options", "minScore", "groups", "payload", "message"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(password_strength::PasswordStrength::new(
                    password_strength::PasswordStrengthOptions {
                        min_score: b.int("minScore")?,
                        common: b.common()?,
                        message: b.string("message")?,
                    },
                )?))
            }
        ),
        "range" => factory!(
            "Range",
            [
                "options",
                "notInRangeMessage",
                "minMessage",
                "maxMessage",
                "invalidMessage",
                "invalidDateTimeMessage",
                "min",
                "minPropertyPath",
                "max",
                "maxPropertyPath",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(range::Range::new(range::RangeOptions {
                    not_in_range_message: b.string("notInRangeMessage")?,
                    min_message: b.string("minMessage")?,
                    max_message: b.string("maxMessage")?,
                    invalid_message: b.string("invalidMessage")?,
                    invalid_date_time_message: b.string("invalidDateTimeMessage")?,
                    min: b.take("min"),
                    min_property_path: b.string("minPropertyPath")?,
                    max: b.take("max"),
                    max_property_path: b.string("maxPropertyPath")?,
                    common: b.common()?,
                })?))
            }
        ),
        "regex" => factory!(
            "Regex",
            [
                "pattern",
                "message",
                "htmlPattern",
                "match",
                "normalizer",
                "groups",
                "payload"
            ],
            1,
            |b: &mut Bound| {
                Ok(shared(regex::Regex::new(regex::RegexOptions {
                    pattern: b.string("pattern")?,
                    message: b.string("message")?,
                    html_pattern: b.string("htmlPattern")?,
                    r#match: b.bool("match")?,
                    normalizer: b.normalizer()?,
                    common: b.common()?,
                })?))
            }
        ),
        "required" => factory!(
            "Required",
            ["constraints", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                Ok(shared(existence::Required::new(constraints, b.common()?)?))
            }
        ),
        "sequentially" => factory!(
            "Sequentially",
            ["constraints", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let constraints = b.nested("constraints");
                Ok(shared(sequentially::Sequentially::new(
                    constraints,
                    b.common()?,
                )?))
            }
        ),
        "type" => factory!(
            "Type",
            ["type", "message", "groups", "payload"],
            1,
            |b: &mut Bound| {
                let ty = names(&b.take("type"));
                let message = b.string("message")?;
                Ok(shared(type_constraint::Type::new(
                    ty,
                    message,
                    b.common()?,
                )?))
            }
        ),
        "audio" => factory!(
            "Audio",
            [
                "maxSize",
                "binaryFormat",
                "mimeTypes",
                "filenameMaxLength",
                "minDuration",
                "maxDuration",
                "minBitrate",
                "maxBitrate",
                "allowedSampleRates",
                "minChannels",
                "maxChannels",
                "allowedCodecs",
                "allowedContainers",
                "notFoundMessage",
                "notReadableMessage",
                "maxSizeMessage",
                "mimeTypesMessage",
                "disallowEmptyMessage",
                "filenameTooLongMessage",
                "uploadIniSizeErrorMessage",
                "uploadFormSizeErrorMessage",
                "uploadPartialErrorMessage",
                "uploadNoFileErrorMessage",
                "uploadNoTmpDirErrorMessage",
                "uploadCantWriteErrorMessage",
                "uploadExtensionErrorMessage",
                "uploadErrorMessage",
                "minDurationMessage",
                "maxDurationMessage",
                "durationNotDetectedMessage",
                "minBitrateMessage",
                "maxBitrateMessage",
                "bitrateNotDetectedMessage",
                "unsupportedSampleRateMessage",
                "sampleRateNotDetectedMessage",
                "minChannelsMessage",
                "maxChannelsMessage",
                "channelsNotDetectedMessage",
                "corruptedMessage",
                "noAudioStreamMessage",
                "multipleAudioStreamsMessage",
                "unsupportedCodecMessage",
                "unsupportedContainerMessage",
                "groups",
                "payload",
                "extensions",
                "extensionsMessage",
                "filenameCharset",
                "filenameCountUnit",
                "filenameCharsetMessage",
            ],
            0,
            |b: &mut Bound| {
                let list = |array: Option<php2rs_compatibility_tools::value::PhpArray>| {
                    array.map(|array| array.values().cloned().collect())
                };
                Ok(shared(audio::Audio::new(audio::AudioOptions {
                    min_duration: b.number("minDuration")?,
                    max_duration: b.number("maxDuration")?,
                    min_bitrate: b.int("minBitrate")?,
                    max_bitrate: b.int("maxBitrate")?,
                    allowed_sample_rates: list(b.array("allowedSampleRates")?),
                    min_channels: b.int("minChannels")?,
                    max_channels: b.int("maxChannels")?,
                    allowed_codecs: list(b.array("allowedCodecs")?),
                    allowed_containers: list(b.array("allowedContainers")?),
                    min_duration_message: b.string("minDurationMessage")?,
                    max_duration_message: b.string("maxDurationMessage")?,
                    duration_not_detected_message: b.string("durationNotDetectedMessage")?,
                    min_bitrate_message: b.string("minBitrateMessage")?,
                    max_bitrate_message: b.string("maxBitrateMessage")?,
                    bitrate_not_detected_message: b.string("bitrateNotDetectedMessage")?,
                    unsupported_sample_rate_message: b.string("unsupportedSampleRateMessage")?,
                    sample_rate_not_detected_message: b.string("sampleRateNotDetectedMessage")?,
                    min_channels_message: b.string("minChannelsMessage")?,
                    max_channels_message: b.string("maxChannelsMessage")?,
                    channels_not_detected_message: b.string("channelsNotDetectedMessage")?,
                    corrupted_message: b.string("corruptedMessage")?,
                    no_audio_stream_message: b.string("noAudioStreamMessage")?,
                    multiple_audio_streams_message: b.string("multipleAudioStreamsMessage")?,
                    unsupported_codec_message: b.string("unsupportedCodecMessage")?,
                    unsupported_container_message: b.string("unsupportedContainerMessage")?,
                    file: file_options(b)?,
                })?))
            }
        ),
        "cron" => factory!(
            "Cron",
            ["message", "groups", "payload", "mode"],
            0,
            |b: &mut Bound| {
                Ok(shared(cron::Cron::new(cron::CronOptions {
                    message: b.string("message")?,
                    mode: b.string("mode")?,
                    common: b.common()?,
                })?))
            }
        ),
        "video" => factory!(
            "Video",
            [
                "maxSize",
                "binaryFormat",
                "mimeTypes",
                "filenameMaxLength",
                "minWidth",
                "maxWidth",
                "maxHeight",
                "minHeight",
                "maxRatio",
                "minRatio",
                "minPixels",
                "maxPixels",
                "allowSquare",
                "allowLandscape",
                "allowPortrait",
                "allowedCodecs",
                "allowedContainers",
                "notFoundMessage",
                "notReadableMessage",
                "maxSizeMessage",
                "mimeTypesMessage",
                "disallowEmptyMessage",
                "filenameTooLongMessage",
                "uploadIniSizeErrorMessage",
                "uploadFormSizeErrorMessage",
                "uploadPartialErrorMessage",
                "uploadNoFileErrorMessage",
                "uploadNoTmpDirErrorMessage",
                "uploadCantWriteErrorMessage",
                "uploadExtensionErrorMessage",
                "uploadErrorMessage",
                "sizeNotDetectedMessage",
                "maxWidthMessage",
                "minWidthMessage",
                "maxHeightMessage",
                "minHeightMessage",
                "minPixelsMessage",
                "maxPixelsMessage",
                "maxRatioMessage",
                "minRatioMessage",
                "allowSquareMessage",
                "allowLandscapeMessage",
                "allowPortraitMessage",
                "corruptedMessage",
                "multipleVideoStreamsMessage",
                "unsupportedCodecMessage",
                "unsupportedContainerMessage",
                "groups",
                "payload",
                "extensions",
                "extensionsMessage",
                "filenameCharset",
                "filenameCountUnit",
                "filenameCharsetMessage",
                "thumbnailNotAllowedMessage"
            ],
            0,
            |b: &mut Bound| {
                let list = |array: Option<php2rs_compatibility_tools::value::PhpArray>| {
                    array.map(|array| array.values().cloned().collect())
                };
                Ok(shared(video::Video::new(video::VideoOptions {
                    min_width: b.int("minWidth")?,
                    max_width: b.int("maxWidth")?,
                    max_height: b.int("maxHeight")?,
                    min_height: b.int("minHeight")?,
                    max_ratio: b.number("maxRatio")?,
                    min_ratio: b.number("minRatio")?,
                    min_pixels: b.number("minPixels")?,
                    max_pixels: b.number("maxPixels")?,
                    allow_square: b.bool("allowSquare")?,
                    allow_landscape: b.bool("allowLandscape")?,
                    allow_portrait: b.bool("allowPortrait")?,
                    allowed_codecs: list(b.array("allowedCodecs")?),
                    allowed_containers: list(b.array("allowedContainers")?),
                    size_not_detected_message: b.string("sizeNotDetectedMessage")?,
                    max_width_message: b.string("maxWidthMessage")?,
                    min_width_message: b.string("minWidthMessage")?,
                    max_height_message: b.string("maxHeightMessage")?,
                    min_height_message: b.string("minHeightMessage")?,
                    min_pixels_message: b.string("minPixelsMessage")?,
                    max_pixels_message: b.string("maxPixelsMessage")?,
                    max_ratio_message: b.string("maxRatioMessage")?,
                    min_ratio_message: b.string("minRatioMessage")?,
                    allow_square_message: b.string("allowSquareMessage")?,
                    allow_landscape_message: b.string("allowLandscapeMessage")?,
                    allow_portrait_message: b.string("allowPortraitMessage")?,
                    corrupted_message: b.string("corruptedMessage")?,
                    multiple_video_streams_message: b.string("multipleVideoStreamsMessage")?,
                    unsupported_codec_message: b.string("unsupportedCodecMessage")?,
                    unsupported_container_message: b.string("unsupportedContainerMessage")?,
                    thumbnail_not_allowed_message: b.string("thumbnailNotAllowedMessage")?,
                    file: file_options(b)?,
                })?))
            }
        ),
        "valid" => factory!(
            "Valid",
            ["options", "groups", "payload", "traverse", "restrictGroups"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let common = b.common()?;
                let traverse = b.bool("traverse")?;
                let restrict_groups = b.bool("restrictGroups")?.unwrap_or(true);
                Ok(shared(
                    valid::Valid::new(common, traverse).with_restrict_groups(restrict_groups),
                ))
            }
        ),

        "bic" => factory!(
            "Bic",
            [
                "options",
                "message",
                "iban",
                "ibanPropertyPath",
                "ibanMessage",
                "groups",
                "payload",
                "mode"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(bic::Bic::new(bic::BicOptions {
                    message: b.string("message")?,
                    iban: b.string("iban")?,
                    iban_property_path: b.string("ibanPropertyPath")?,
                    iban_message: b.string("ibanMessage")?,
                    common: b.common()?,
                    mode: b.string("mode")?,
                })?))
            }
        ),
        "blank" => message_only!("Blank", blank::Blank),
        "cardscheme" => factory!(
            "CardScheme",
            ["schemes", "message", "groups", "payload"],
            1,
            |b: &mut Bound| {
                let schemes = names(&b.take("schemes"));
                let message = b.string("message")?;
                Ok(shared(card_scheme::CardScheme::new(
                    schemes,
                    message.as_deref(),
                    b.common()?,
                )?))
            }
        ),
        "cascade" => factory!("Cascade", ["exclude"], 0, |b: &mut Bound| {
            let exclude =
                names(&b.take("exclude")).map_or_else(Vec::new, |names| names.as_slice().to_vec());
            Ok(shared(cascade::Cascade::new(exclude)))
        }),
        "charset" => factory!(
            "Charset",
            ["encodings", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let encodings = names(&b.take("encodings"));
                let message = b.string("message")?;
                Ok(shared(charset::Charset::new(
                    encodings,
                    message,
                    b.common()?,
                )?))
            }
        ),
        "cidr" => factory!(
            "Cidr",
            [
                "options",
                "version",
                "netmaskMin",
                "netmaskMax",
                "message",
                "groups",
                "payload",
                "normalizer"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(cidr::Cidr::new(cidr::CidrOptions {
                    version: b.string("version")?,
                    netmask_min: b.int("netmaskMin")?,
                    netmask_max: b.int("netmaskMax")?,
                    message: b.string("message")?,
                    common: b.common()?,
                    normalizer: b.normalizer()?,
                })?))
            }
        ),
        "count" => factory!(
            "Count",
            [
                "exactly",
                "min",
                "max",
                "divisibleBy",
                "exactMessage",
                "minMessage",
                "maxMessage",
                "divisibleByMessage",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                Ok(shared(count::Count::new(count::CountOptions {
                    exactly: b.int("exactly")?,
                    min: b.int("min")?,
                    max: b.int("max")?,
                    divisible_by: b.int("divisibleBy")?,
                    exact_message: b.string("exactMessage")?,
                    min_message: b.string("minMessage")?,
                    max_message: b.string("maxMessage")?,
                    divisible_by_message: b.string("divisibleByMessage")?,
                    common: b.common()?,
                })?))
            }
        ),
        "country" => factory!(
            "Country",
            ["options", "message", "alpha3", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(country::Country::new(country::CountryOptions {
                    message: b.string("message")?,
                    alpha3: b.bool("alpha3")?,
                    common: b.common()?,
                })))
            }
        ),
        "csscolor" => factory!(
            "CssColor",
            ["formats", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                Ok(shared(css_color::CssColor::new(
                    css_color::CssColorOptions {
                        formats: names(&b.take("formats")),
                        message: b.string("message")?,
                        common: b.common()?,
                    },
                )?))
            }
        ),
        "currency" => message_only!("Currency", currency::Currency),
        "date" => message_only!("Date", date::Date),
        "datetime" => factory!(
            "DateTime",
            ["format", "message", "groups", "payload"],
            0,
            |b: &mut Bound| {
                let format = b.string("format")?;
                let message = b.string("message")?;
                Ok(shared(date_time::DateTime::new(
                    format,
                    message,
                    b.common()?,
                )))
            }
        ),
        "disableautomapping" => factory!(
            "DisableAutoMapping",
            ["options", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(auto_mapping::DisableAutoMapping::new(
                    b.take("payload"),
                )))
            }
        ),
        "divisibleby" => comparison!("DivisibleBy", divisible_by::DivisibleBy),
        "enableautomapping" => factory!(
            "EnableAutoMapping",
            ["options", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(auto_mapping::EnableAutoMapping::new(
                    b.take("payload"),
                )))
            }
        ),
        "equalto" => comparison!("EqualTo", comparisons::EqualTo),
        "expressionsyntax" => factory!(
            "ExpressionSyntax",
            [
                "options",
                "message",
                "service",
                "allowedVariables",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let message = b.string("message")?;
                let service = b.string("service")?;
                let allowed_variables = b.array("allowedVariables")?.map(|names| {
                    names
                        .values()
                        .map(|v| {
                            v.to_php_string()
                                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
                        })
                        .collect()
                });
                Ok(shared(expression_syntax::ExpressionSyntax::new(
                    expression_syntax::ExpressionSyntaxOptions {
                        message,
                        service,
                        allowed_variables,
                        common: b.common()?,
                    },
                )))
            }
        ),
        "file" => factory!(
            "File",
            [
                "options",
                "maxSize",
                "binaryFormat",
                "mimeTypes",
                "filenameMaxLength",
                "notFoundMessage",
                "notReadableMessage",
                "maxSizeMessage",
                "mimeTypesMessage",
                "disallowEmptyMessage",
                "filenameTooLongMessage",
                "uploadIniSizeErrorMessage",
                "uploadFormSizeErrorMessage",
                "uploadPartialErrorMessage",
                "uploadNoFileErrorMessage",
                "uploadNoTmpDirErrorMessage",
                "uploadCantWriteErrorMessage",
                "uploadExtensionErrorMessage",
                "uploadErrorMessage",
                "groups",
                "payload",
                "extensions",
                "extensionsMessage",
                "filenameCharset",
                "filenameCountUnit",
                "filenameCharsetMessage"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(file::File::new(file_options(b)?)?))
            }
        ),
        "greaterthan" => comparison!("GreaterThan", comparisons::GreaterThan),
        "greaterthanorequal" => comparison!("GreaterThanOrEqual", comparisons::GreaterThanOrEqual),
        "hostname" => factory!(
            "Hostname",
            ["options", "message", "requireTld", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(hostname::Hostname::new(hostname::HostnameOptions {
                    message: b.string("message")?,
                    require_tld: b.bool("requireTld")?,
                    common: b.common()?,
                })))
            }
        ),
        "iban" => message_only!("Iban", iban::Iban),
        "identicalto" => comparison!("IdenticalTo", comparisons::IdenticalTo),
        "image" => factory!(
            "Image",
            [
                "options",
                "maxSize",
                "binaryFormat",
                "mimeTypes",
                "filenameMaxLength",
                "minWidth",
                "maxWidth",
                "maxHeight",
                "minHeight",
                "maxRatio",
                "minRatio",
                "minPixels",
                "maxPixels",
                "allowSquare",
                "allowLandscape",
                "allowPortrait",
                "detectCorrupted",
                "notFoundMessage",
                "notReadableMessage",
                "maxSizeMessage",
                "mimeTypesMessage",
                "disallowEmptyMessage",
                "filenameTooLongMessage",
                "uploadIniSizeErrorMessage",
                "uploadFormSizeErrorMessage",
                "uploadPartialErrorMessage",
                "uploadNoFileErrorMessage",
                "uploadNoTmpDirErrorMessage",
                "uploadCantWriteErrorMessage",
                "uploadExtensionErrorMessage",
                "uploadErrorMessage",
                "sizeNotDetectedMessage",
                "maxWidthMessage",
                "minWidthMessage",
                "maxHeightMessage",
                "minHeightMessage",
                "minPixelsMessage",
                "maxPixelsMessage",
                "maxRatioMessage",
                "minRatioMessage",
                "allowSquareMessage",
                "allowLandscapeMessage",
                "allowPortraitMessage",
                "corruptedMessage",
                "groups",
                "payload",
                "extensions",
                "extensionsMessage",
                "filenameCharset",
                "filenameCountUnit",
                "filenameCharsetMessage"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(image::Image::new(image::ImageOptions {
                    min_width: b.int("minWidth")?,
                    max_width: b.int("maxWidth")?,
                    max_height: b.int("maxHeight")?,
                    min_height: b.int("minHeight")?,
                    max_ratio: b.number("maxRatio")?,
                    min_ratio: b.number("minRatio")?,
                    min_pixels: b.number("minPixels")?,
                    max_pixels: b.number("maxPixels")?,
                    allow_square: b.bool("allowSquare")?,
                    allow_landscape: b.bool("allowLandscape")?,
                    allow_portrait: b.bool("allowPortrait")?,
                    detect_corrupted: b.bool("detectCorrupted")?,
                    size_not_detected_message: b.string("sizeNotDetectedMessage")?,
                    max_width_message: b.string("maxWidthMessage")?,
                    min_width_message: b.string("minWidthMessage")?,
                    max_height_message: b.string("maxHeightMessage")?,
                    min_height_message: b.string("minHeightMessage")?,
                    min_pixels_message: b.string("minPixelsMessage")?,
                    max_pixels_message: b.string("maxPixelsMessage")?,
                    max_ratio_message: b.string("maxRatioMessage")?,
                    min_ratio_message: b.string("minRatioMessage")?,
                    allow_square_message: b.string("allowSquareMessage")?,
                    allow_landscape_message: b.string("allowLandscapeMessage")?,
                    allow_portrait_message: b.string("allowPortraitMessage")?,
                    corrupted_message: b.string("corruptedMessage")?,
                    file: file_options(b)?,
                })?))
            }
        ),
        "ip" => factory!(
            "Ip",
            [
                "options",
                "version",
                "message",
                "normalizer",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(ip::Ip::new(ip::IpOptions {
                    version: b.string("version")?,
                    message: b.string("message")?,
                    normalizer: b.normalizer()?,
                    common: b.common()?,
                })?))
            }
        ),
        "isbn" => factory!(
            "Isbn",
            [
                "type",
                "message",
                "isbn10Message",
                "isbn13Message",
                "bothIsbnMessage",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                Ok(shared(isbn::Isbn::new(isbn::IsbnOptions {
                    r#type: b.string("type")?,
                    message: b.string("message")?,
                    isbn10_message: b.string("isbn10Message")?,
                    isbn13_message: b.string("isbn13Message")?,
                    both_isbn_message: b.string("bothIsbnMessage")?,
                    common: b.common()?,
                })))
            }
        ),
        "isfalse" => message_only!("IsFalse", is_false::IsFalse),
        "isin" => message_only!("Isin", isin::Isin),
        "isnull" => message_only!("IsNull", is_null::IsNull),
        "issn" => factory!(
            "Issn",
            [
                "options",
                "message",
                "caseSensitive",
                "requireHyphen",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(issn::Issn::new(issn::IssnOptions {
                    message: b.string("message")?,
                    case_sensitive: b.bool("caseSensitive")?,
                    require_hyphen: b.bool("requireHyphen")?,
                    common: b.common()?,
                })))
            }
        ),
        "json" => message_only!("Json", json::Json),
        "language" => factory!(
            "Language",
            ["options", "message", "alpha3", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(language::Language::new(language::LanguageOptions {
                    message: b.string("message")?,
                    alpha3: b.bool("alpha3")?,
                    common: b.common()?,
                })))
            }
        ),
        "lessthan" => comparison!("LessThan", comparisons::LessThan),
        "lessthanorequal" => comparison!("LessThanOrEqual", comparisons::LessThanOrEqual),
        "locale" => factory!(
            "Locale",
            ["options", "message", "canonicalize", "groups", "payload"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(locale::Locale::new(locale::LocaleOptions {
                    message: b.string("message")?,
                    canonicalize: b.bool("canonicalize")?,
                    common: b.common()?,
                })))
            }
        ),
        "luhn" => message_only!("Luhn", luhn::Luhn),
        "macaddress" => factory!(
            "MacAddress",
            ["message", "type", "normalizer", "groups", "payload"],
            0,
            |b: &mut Bound| {
                Ok(shared(mac_address::MacAddress::new(
                    mac_address::MacAddressOptions {
                        message: b.string_with_default("message")?,
                        r#type: b.string_with_default("type")?,
                        normalizer: b.normalizer()?,
                        common: b.common()?,
                    },
                )?))
            }
        ),
        "negative" => zero_comparison!("Negative", comparisons::Negative),
        "negativeorzero" => zero_comparison!("NegativeOrZero", comparisons::NegativeOrZero),
        "notequalto" => comparison!("NotEqualTo", comparisons::NotEqualTo),
        "notidenticalto" => comparison!("NotIdenticalTo", comparisons::NotIdenticalTo),
        "positive" => zero_comparison!("Positive", comparisons::Positive),
        "positiveorzero" => zero_comparison!("PositiveOrZero", comparisons::PositiveOrZero),
        "time" => factory!(
            "Time",
            ["options", "message", "groups", "payload", "withSeconds"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(time::Time::new(time::TimeOptions {
                    message: b.string("message")?,
                    common: b.common()?,
                    with_seconds: b.bool("withSeconds")?,
                })))
            }
        ),
        "timezone" => factory!(
            "Timezone",
            [
                "zone",
                "message",
                "countryCode",
                "intlCompatible",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                Ok(shared(timezone::Timezone::new(
                    timezone::TimezoneOptions {
                        zone: b.int("zone")?,
                        message: b.string("message")?,
                        country_code: b.string("countryCode")?,
                        intl_compatible: b.bool("intlCompatible")?,
                        common: b.common()?,
                    },
                )?))
            }
        ),
        "traverse" => factory!("Traverse", ["traverse", "payload"], 0, |b: &mut Bound| {
            let mut traverse = traverse::Traverse::new(b.bool("traverse")?);
            traverse.base.payload = b.take("payload");
            Ok(shared(traverse))
        }),
        "ulid" => factory!(
            "Ulid",
            ["options", "message", "groups", "payload", "format"],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(ulid::Ulid::new(ulid::UlidOptions {
                    message: b.string("message")?,
                    common: b.common()?,
                    format: b.string("format")?,
                })?))
            }
        ),
        "unique" => factory!(
            "Unique",
            [
                "options",
                "message",
                "normalizer",
                "groups",
                "payload",
                "fields",
                "errorPath",
                "stopOnFirstError"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let message = b.string("message")?;
                let normalizer = match b.take("normalizer") {
                    Value::Null => None,
                    Value::String(name) if name.as_bytes() == b"intval" => {
                        Some(unique::ValueNormalizer::intval())
                    }
                    callable if is_callable_object(&callable) => {
                        Some(unique::ValueNormalizer::new(move |value| {
                            call_object(&callable, value)
                        }))
                    }
                    other => {
                        return Err(Error::new(
                            Class::InvalidArgument,
                            format!(
                                "The \"normalizer\" option must be a valid callable (\"{}\" given).",
                                other.debug_type()
                            ),
                        ));
                    }
                };
                let common = b.common()?;
                let fields = match b.take("fields") {
                    Value::Null => None,
                    other => Some(other),
                };
                Ok(shared(unique::Unique::new(unique::UniqueOptions {
                    message,
                    normalizer,
                    common,
                    fields,
                    error_path: b.string("errorPath")?,
                    stop_on_first_error: b.bool("stopOnFirstError")?,
                })))
            }
        ),
        "url" => factory!(
            "Url",
            [
                "options",
                "message",
                "protocols",
                "relativeProtocol",
                "normalizer",
                "groups",
                "payload",
                "requireTld",
                "tldMessage"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                Ok(shared(url::Url::new(url::UrlOptions {
                    message: b.string("message")?,
                    protocols: names(&b.take("protocols")),
                    relative_protocol: b.bool("relativeProtocol")?,
                    normalizer: b.normalizer()?,
                    common: b.common()?,
                    require_tld: b.bool("requireTld")?,
                    tld_message: b.string("tldMessage")?,
                })))
            }
        ),
        "uuid" => factory!(
            "Uuid",
            [
                "options",
                "message",
                "versions",
                "strict",
                "normalizer",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                b.no_options("?array")?;
                let message = b.string("message")?;
                let versions = match b.take("versions") {
                    Value::Null => None,
                    Value::Array(array) => Some(
                        array
                            .values()
                            .map(php2rs_compatibility_tools::value::ops::to_int)
                            .collect(),
                    ),
                    other => Some(vec![php2rs_compatibility_tools::value::ops::to_int(&other)]),
                };
                Ok(shared(uuid::Uuid::new(uuid::UuidOptions {
                    message,
                    versions,
                    strict: b.bool("strict")?,
                    normalizer: b.normalizer()?,
                    common: b.common()?,
                })))
            }
        ),
        "week" => factory!(
            "Week",
            [
                "min",
                "max",
                "invalidFormatMessage",
                "invalidWeekNumberMessage",
                "tooLowMessage",
                "tooHighMessage",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                Ok(shared(week::Week::new(week::WeekOptions {
                    min: b.string("min")?,
                    max: b.string("max")?,
                    invalid_format_message: b.string_with_default("invalidFormatMessage")?,
                    invalid_week_number_message: b
                        .string_with_default("invalidWeekNumberMessage")?,
                    too_low_message: b.string_with_default("tooLowMessage")?,
                    too_high_message: b.string_with_default("tooHighMessage")?,
                    common: b.common()?,
                })?))
            }
        ),
        "when" => factory!(
            "When",
            [
                "expression",
                "constraints",
                "values",
                "groups",
                "payload",
                "options",
                "otherwise"
            ],
            1,
            |b: &mut Bound| {
                let expression = match b.take("expression") {
                    Value::String(source) => ExpressionSource::String(source),
                    other => {
                        return Err(Error::new(
                            Class::InvalidArgument,
                            format!(
                                "A \"{}\" expression is not one this port can build from arguments.",
                                other.debug_type()
                            ),
                        ));
                    }
                };
                let constraints = match b.take("constraints") {
                    Value::Null => None,
                    other => Some(super::arguments::nested(other)),
                };
                let values = b.array("values")?;
                let common = b.common()?;
                b.no_options("?array")?;
                let otherwise = b.nested("otherwise");
                Ok(shared(when::When::new(
                    expression,
                    constraints,
                    when::WhenOptions {
                        values,
                        otherwise,
                        common,
                    },
                )?))
            }
        ),
        "wordcount" => factory!(
            "WordCount",
            [
                "min",
                "max",
                "locale",
                "minMessage",
                "maxMessage",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                Ok(shared(word_count::WordCount::new(
                    word_count::WordCountOptions {
                        min: b.int("min")?,
                        max: b.int("max")?,
                        locale: b.string("locale")?,
                        min_message: b.string("minMessage")?,
                        max_message: b.string("maxMessage")?,
                        common: b.common()?,
                    },
                )?))
            }
        ),
        "xml" => factory!(
            "Xml",
            [
                "formatMessage",
                "schemaMessage",
                "tooLargeMessage",
                "schemaPath",
                "schemaFlags",
                "maxSize",
                "groups",
                "payload"
            ],
            0,
            |b: &mut Bound| {
                Ok(shared(xml::Xml::new(xml::XmlOptions {
                    format_message: b.string_with_default("formatMessage")?,
                    schema_message: b.string_with_default("schemaMessage")?,
                    too_large_message: b.string_with_default("tooLargeMessage")?,
                    schema_path: b.string("schemaPath")?,
                    schema_flags: b.int("schemaFlags")?,
                    max_size: b.int("maxSize")?,
                    common: b.common()?,
                })?))
            }
        ),
        "yaml" => factory!(
            "Yaml",
            ["message", "flags", "groups", "payload"],
            0,
            |b: &mut Bound| {
                Ok(shared(yaml::Yaml::new(yaml::YamlOptions {
                    message: b.string_with_default("message")?,
                    flags: b.int("flags")?,
                    common: b.common()?,
                })?))
            }
        ),
        _ => return None,
    })
}
