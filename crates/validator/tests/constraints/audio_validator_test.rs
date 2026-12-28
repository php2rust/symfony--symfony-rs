//! Port of AudioValidatorTest.php. Skipped, as upstream, without an
//! `ffprobe` binary (the cloud container has one). The fixtures are read
//! from `upstream/`.
//!
//! Upstream: symfony/validator Tests/Constraints/AudioValidatorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_validator::constraints::audio::{Audio, AudioOptions, AudioValidator};
use php2rs_rustfony_validator::constraints::file::FileOptions;
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::constraints::file_validator_test_case::fixture;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(AudioValidator))
}

fn audio(options: AudioOptions) -> Audio {
    match Audio::new(options) {
        Ok(audio) => audio,
        Err(error) => panic!("{error:?}"),
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn message() -> Option<String> {
    Some("myMessage".to_owned())
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn strings(values: &[&str]) -> Option<Vec<Value>> {
    Some(values.iter().map(|value| Value::from(*value)).collect())
}

/// A fixture's path as a value, or `None` when `upstream/` is not fetched.
fn path(name: &str) -> Option<Value> {
    fixture(name).map(|path| Value::String(PhpString::from(path)))
}

fn quoted(value: &Value) -> String {
    format!(
        "\"{}\"",
        value.to_php_string().unwrap_or_default().to_string_lossy()
    )
}

/// Validates `value`: `None` (with a note) without `ffprobe`
/// (`setUpBeforeClass()`'s skip).
fn validate(
    value: &Value,
    constraint: &Audio,
) -> Result<Option<ConstraintValidatorTestCase>, Error> {
    let mut test = test_case();
    match test.validate(value, constraint) {
        Ok(()) => Ok(Some(test)),
        Err(error) if error.message.contains("The ffprobe binary is required") => {
            eprintln!("skipped: the ffprobe binary is required to run this test");
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Validates the fixture `name` and asserts no violation.
fn assert_valid(name: &str, options: AudioOptions) -> Result<(), Error> {
    if let Some(value) = path(name)
        && let Some(test) = validate(&value, &audio(options))?
    {
        test.assert_no_violation();
    }
    Ok(())
}

/// Validates the fixture `name` and asserts the violation `myMessage`.
fn assert_invalid(
    name: &str,
    options: AudioOptions,
    parameters: &[(&str, &str)],
    code: &str,
) -> Result<(), Error> {
    if let Some(value) = path(name)
        && let Some(test) = validate(&value, &audio(options))?
    {
        let mut violation = test.build_violation("myMessage");
        for (name, value) in parameters {
            violation = violation.set_parameter(name, *value);
        }
        violation.set_code(code).assert_raised();
    }
    Ok(())
}

/// Validates `test.mp3` and asserts a `ConstraintDefinitionException` with
/// `message`.
fn assert_definition_error(options: AudioOptions, message: &str) {
    let Some(value) = path("test.mp3") else {
        return;
    };
    match validate(&value, &audio(options)) {
        Err(error) => {
            assert_eq!(error.class, Class::ConstraintDefinition);
            assert_eq!(error.message, message);
        }
        Ok(None) => {}
        Ok(Some(_)) => panic!("expected a ConstraintDefinitionException"),
    }
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    if let Some(test) = validate(&Value::Null, &audio(AudioOptions::default()))? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    if let Some(test) = validate(&Value::from(""), &audio(AudioOptions::default()))? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidAudio() -> Result<(), Error> {
    assert_valid("test.mp3", AudioOptions::default())
}

#[test]
fn testValidAudioWithFilenameStartingWithHyphen() -> Result<(), Error> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let Some(source) = fixture("test.mp3") else {
        return Ok(());
    };
    // basename(tempnam(getcwd(), '-audio-')): a relative name
    let filename = format!(
        "-audio-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let source = php2rs_compatibility_tools::value::path::to_path(&source).unwrap_or_default();
    if let Err(error) = std::fs::copy(source, &filename) {
        panic!("{error}");
    }

    let constraint = audio(AudioOptions {
        max_duration: Some(Number::Int(5)),
        ..AudioOptions::default()
    });
    let result = validate(&Value::string(filename.as_str()), &constraint);
    let _ = std::fs::remove_file(&filename);

    if let Some(test) = result? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testFileNotFound() -> Result<(), Error> {
    let constraint = audio(AudioOptions {
        file: FileOptions {
            not_found_message: message(),
            ..FileOptions::default()
        },
        ..AudioOptions::default()
    });
    if let Some(test) = validate(&Value::from("foobar"), &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ file }}", "\"foobar\"")
            .set_code(Audio::NOT_FOUND_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidMimeType() -> Result<(), Error> {
    let constraint = audio(AudioOptions::default());
    if let Some(value) = path("test.gif")
        && let Some(test) = validate(&value, &constraint)?
    {
        assert_eq!(constraint.file.mime_types, Value::from("audio/*"));

        test.build_violation("This file is not a valid audio file.")
            .set_parameter("{{ file }}", quoted(&value))
            .set_parameter("{{ type }}", "\"image/gif\"")
            .set_parameter("{{ types }}", "\"audio/*\"")
            .set_parameter("{{ name }}", "\"test.gif\"")
            .set_code(Audio::INVALID_MIME_TYPE_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidMimeTypeWithNarrowedSet() -> Result<(), Error> {
    let constraint = audio(AudioOptions {
        file: FileOptions {
            mime_types: Some(Value::Array(PhpArray::list([
                Value::from("audio/flac"),
                Value::from("audio/ogg"),
            ]))),
            ..FileOptions::default()
        },
        ..AudioOptions::default()
    });
    if let Some(value) = path("test.mp3")
        && let Some(test) = validate(&value, &constraint)?
    {
        test.build_violation("The mime type of the file is invalid ({{ type }}). Allowed mime types are {{ types }}.")
            .set_parameter("{{ file }}", quoted(&value))
            .set_parameter("{{ type }}", "\"audio/mpeg\"")
            .set_parameter("{{ types }}", "\"audio/flac\", \"audio/ogg\"")
            .set_parameter("{{ name }}", "\"test.mp3\"")
            .set_code(Audio::INVALID_MIME_TYPE_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testCorruptedAudio() -> Result<(), Error> {
    assert_invalid(
        "test_corrupted.m4a",
        AudioOptions {
            allowed_codecs: strings(&["mp3"]),
            corrupted_message: message(),
            ..AudioOptions::default()
        },
        &[],
        Audio::CORRUPTED_AUDIO_ERROR,
    )
}

#[test]
fn testFileWithoutAudioStream() -> Result<(), Error> {
    assert_invalid(
        "test.mp4",
        AudioOptions {
            file: FileOptions {
                mime_types: Some(Value::Array(PhpArray::list([Value::from("video/mp4")]))),
                ..FileOptions::default()
            },
            allowed_codecs: strings(&["mp3"]),
            no_audio_stream_message: message(),
            ..AudioOptions::default()
        },
        &[],
        Audio::NO_AUDIO_STREAM_ERROR,
    )
}

#[test]
fn testMultipleAudioStreams() -> Result<(), Error> {
    assert_invalid(
        "test_multi_stream.ogg",
        AudioOptions {
            min_channels: Some(1),
            multiple_audio_streams_message: message(),
            ..AudioOptions::default()
        },
        &[],
        Audio::MULTIPLE_AUDIO_STREAMS_ERROR,
    )
}

#[test]
fn testAllowedCodec() -> Result<(), Error> {
    assert_valid(
        "test.mp3",
        AudioOptions {
            allowed_codecs: strings(&["MP3", "aac"]),
            ..AudioOptions::default()
        },
    )
}

#[test]
fn testUnsupportedCodec() -> Result<(), Error> {
    assert_invalid(
        "test.mp3",
        AudioOptions {
            allowed_codecs: strings(&["aac"]),
            unsupported_codec_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ codec }}", "mp3")],
        Audio::UNSUPPORTED_AUDIO_CODEC_ERROR,
    )
}

#[test]
fn testAllowedContainer() -> Result<(), Error> {
    assert_valid(
        "test.mp3",
        AudioOptions {
            allowed_containers: strings(&["MP3", "wav"]),
            ..AudioOptions::default()
        },
    )
}

#[test]
fn testUnsupportedContainer() -> Result<(), Error> {
    assert_invalid(
        "test.mp3",
        AudioOptions {
            allowed_containers: strings(&["wav"]),
            unsupported_container_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ container }}", "mp3")],
        Audio::UNSUPPORTED_AUDIO_CONTAINER_ERROR,
    )
}

// The duration checks use the PCM fixture: its duration is the sample count
// divided by the sample rate, identical on every ffprobe build, while MP3
// durations vary with how the encoder delay is accounted for.
#[test]
fn testValidDuration() -> Result<(), Error> {
    assert_valid(
        "test_8khz.wav",
        AudioOptions {
            min_duration: Some(Number::Float(0.5)),
            max_duration: Some(Number::Int(5)),
            ..AudioOptions::default()
        },
    )
}

#[test]
fn testDurationTooShort() -> Result<(), Error> {
    assert_invalid(
        "test_8khz.wav",
        AudioOptions {
            min_duration: Some(Number::Int(5)),
            min_duration_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ duration }}", "1"), ("{{ min_duration }}", "5")],
        Audio::TOO_SHORT_ERROR,
    )
}

#[test]
fn testDurationTooLong() -> Result<(), Error> {
    assert_invalid(
        "test_8khz.wav",
        AudioOptions {
            max_duration: Some(Number::Float(0.5)),
            max_duration_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ duration }}", "1"), ("{{ max_duration }}", "0.5")],
        Audio::TOO_LONG_ERROR,
    )
}

#[test]
fn testValidBitrate() -> Result<(), Error> {
    assert_valid(
        "test.mp3",
        AudioOptions {
            min_bitrate: Some(64_000),
            max_bitrate: Some(320_000),
            ..AudioOptions::default()
        },
    )
}

#[test]
fn testBitrateTooLow() -> Result<(), Error> {
    assert_invalid(
        "test.mp3",
        AudioOptions {
            min_bitrate: Some(192_000),
            min_bitrate_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ bitrate }}", "128000"), ("{{ min_bitrate }}", "192000")],
        Audio::BITRATE_TOO_LOW_ERROR,
    )
}

#[test]
fn testBitrateTooHigh() -> Result<(), Error> {
    assert_invalid(
        "test.mp3",
        AudioOptions {
            max_bitrate: Some(64_000),
            max_bitrate_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ bitrate }}", "128000"), ("{{ max_bitrate }}", "64000")],
        Audio::BITRATE_TOO_HIGH_ERROR,
    )
}

#[test]
fn testAllowedSampleRate() -> Result<(), Error> {
    assert_valid(
        "test.mp3",
        AudioOptions {
            allowed_sample_rates: Some(vec![Value::Int(44_100), Value::Int(48_000)]),
            ..AudioOptions::default()
        },
    )
}

#[test]
fn testUnsupportedSampleRate() -> Result<(), Error> {
    assert_invalid(
        "test_8khz.wav",
        AudioOptions {
            allowed_sample_rates: Some(vec![Value::Int(44_100)]),
            unsupported_sample_rate_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ sample_rate }}", "8000")],
        Audio::UNSUPPORTED_SAMPLE_RATE_ERROR,
    )
}

#[test]
fn testValidChannels() -> Result<(), Error> {
    assert_valid(
        "test.mp3",
        AudioOptions {
            min_channels: Some(1),
            max_channels: Some(2),
            ..AudioOptions::default()
        },
    )
}

#[test]
fn testTooFewChannels() -> Result<(), Error> {
    assert_invalid(
        "test_mono.mp3",
        AudioOptions {
            min_channels: Some(2),
            min_channels_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ channels }}", "1"), ("{{ min_channels }}", "2")],
        Audio::TOO_FEW_CHANNELS_ERROR,
    )
}

#[test]
fn testTooManyChannels() -> Result<(), Error> {
    assert_invalid(
        "test.mp3",
        AudioOptions {
            max_channels: Some(1),
            max_channels_message: message(),
            ..AudioOptions::default()
        },
        &[("{{ channels }}", "2"), ("{{ max_channels }}", "1")],
        Audio::TOO_MANY_CHANNELS_ERROR,
    )
}

#[test]
fn testInvalidMinDuration() {
    assert_definition_error(
        AudioOptions {
            min_duration: Some(Number::Int(-1)),
            ..AudioOptions::default()
        },
        "\"-1\" is not a valid minimum duration.",
    );
}

#[test]
fn testInvalidMaxBitrate() {
    assert_definition_error(
        AudioOptions {
            max_bitrate: Some(-1),
            ..AudioOptions::default()
        },
        "\"-1\" is not a valid maximum bitrate.",
    );
}

#[test]
fn testInvalidMinChannels() {
    assert_definition_error(
        AudioOptions {
            min_channels: Some(-1),
            ..AudioOptions::default()
        },
        "\"-1\" is not a valid minimum amount of channels.",
    );
}

#[test]
fn testZeroMaxDurationIsInvalid() {
    assert_definition_error(
        AudioOptions {
            max_duration: Some(Number::Int(0)),
            ..AudioOptions::default()
        },
        "\"0\" is not a valid maximum duration.",
    );
}

#[test]
fn testZeroMaxBitrateIsInvalid() {
    assert_definition_error(
        AudioOptions {
            max_bitrate: Some(0),
            ..AudioOptions::default()
        },
        "\"0\" is not a valid maximum bitrate.",
    );
}

#[test]
fn testZeroMaxChannelsIsInvalid() {
    assert_definition_error(
        AudioOptions {
            max_channels: Some(0),
            ..AudioOptions::default()
        },
        "\"0\" is not a valid maximum amount of channels.",
    );
}

#[test]
fn testZeroMinimumsAreAccepted() -> Result<(), Error> {
    assert_valid(
        "test.mp3",
        AudioOptions {
            min_duration: Some(Number::Int(0)),
            min_bitrate: Some(0),
            min_channels: Some(0),
            ..AudioOptions::default()
        },
    )
}
