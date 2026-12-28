//! Port of VideoValidatorTest.php. Skipped, as upstream, without an
//! `ffprobe` binary (the cloud container has one).
//!
//! Upstream: symfony/validator Tests/Constraints/VideoValidatorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_validator::constraints::file::FileOptions;
use php2rs_rustfony_validator::constraints::video::{Video, VideoOptions, VideoValidator};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::constraints::file_validator_test_case::fixture;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(VideoValidator))
}

/// `new Video(...)`, or `None` (with a note) without `ffprobe`
/// (`setUpBeforeClass()`'s skip).
fn video(options: VideoOptions) -> Option<Video> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    if !std::env::split_paths(&path).any(|dir| dir.join("ffprobe").is_file()) {
        eprintln!("skipped: the ffprobe binary is required to run this test");
        return None;
    }
    match Video::new(options) {
        Ok(video) => Some(video),
        Err(error) => panic!("{error:?}"),
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn message() -> Option<String> {
    Some("myMessage".to_owned())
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

/// Validates a fixture with a constraint: `None` when the test is skipped.
fn validate(
    name: &str,
    options: VideoOptions,
) -> Result<Option<ConstraintValidatorTestCase>, Error> {
    let (Some(value), Some(constraint)) = (path(name), video(options)) else {
        return Ok(None);
    };
    let mut test = test_case();
    test.validate(&value, &constraint)?;
    Ok(Some(test))
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let Some(constraint) = video(VideoOptions::default()) else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&Value::Null, &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let Some(constraint) = video(VideoOptions::default()) else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&Value::string(""), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidVideo() -> Result<(), Error> {
    if let Some(test) = validate("test.mp4", VideoOptions::default())? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testValidVideoWithFilenameStartingWithHyphen() -> Result<(), Error> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let (Some(source), Some(constraint)) = (fixture("test.mp4"), video(VideoOptions::default()))
    else {
        return Ok(());
    };
    // basename(tempnam(getcwd(), '-video-')): a relative name
    let filename = format!(
        "-video-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let source = php2rs_compatibility_tools::value::path::to_path(&source).unwrap_or_default();
    if let Err(error) = std::fs::copy(source, &filename) {
        panic!("{error}");
    }

    let mut test = test_case();
    let result = test.validate(&Value::string(filename.as_str()), &constraint);
    let _ = std::fs::remove_file(&filename);
    result?;

    test.assert_no_violation();
    Ok(())
}

#[test]
fn testFileNotFound() -> Result<(), Error> {
    let Some(constraint) = video(VideoOptions {
        file: FileOptions {
            not_found_message: message(),
            ..FileOptions::default()
        },
        ..VideoOptions::default()
    }) else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&Value::string("foobar"), &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ file }}", "\"foobar\"")
        .set_code(Video::NOT_FOUND_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testValidSize() -> Result<(), Error> {
    let options = VideoOptions {
        min_width: Some(1),
        max_width: Some(2),
        min_height: Some(1),
        max_height: Some(2),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testWidthTooSmall() -> Result<(), Error> {
    let options = VideoOptions {
        min_width: Some(3),
        min_width_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", "2")
            .set_parameter("{{ min_width }}", "3")
            .set_code(Video::TOO_NARROW_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testWidthTooBig() -> Result<(), Error> {
    let options = VideoOptions {
        max_width: Some(1),
        max_width_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", "2")
            .set_parameter("{{ max_width }}", "1")
            .set_code(Video::TOO_WIDE_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testHeightTooSmall() -> Result<(), Error> {
    let options = VideoOptions {
        min_height: Some(3),
        min_height_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ height }}", "2")
            .set_parameter("{{ min_height }}", "3")
            .set_code(Video::TOO_LOW_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testHeightTooBig() -> Result<(), Error> {
    let options = VideoOptions {
        max_height: Some(1),
        max_height_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ height }}", "2")
            .set_parameter("{{ max_height }}", "1")
            .set_code(Video::TOO_HIGH_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testPixelsTooFew() -> Result<(), Error> {
    let options = VideoOptions {
        min_pixels: Some(Number::Int(5)),
        min_pixels_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ pixels }}", "4")
            .set_parameter("{{ min_pixels }}", "5")
            .set_parameter("{{ height }}", "2")
            .set_parameter("{{ width }}", "2")
            .set_code(Video::TOO_FEW_PIXEL_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testPixelsTooMany() -> Result<(), Error> {
    let options = VideoOptions {
        max_pixels: Some(Number::Int(3)),
        max_pixels_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ pixels }}", "4")
            .set_parameter("{{ max_pixels }}", "3")
            .set_parameter("{{ height }}", "2")
            .set_parameter("{{ width }}", "2")
            .set_code(Video::TOO_MANY_PIXEL_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testRatioTooSmall() -> Result<(), Error> {
    let options = VideoOptions {
        min_ratio: Some(Number::Int(2)),
        min_ratio_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ ratio }}", Value::Int(1))
            .set_parameter("{{ min_ratio }}", Value::Int(2))
            .set_code(Video::RATIO_TOO_SMALL_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testRatioTooBig() -> Result<(), Error> {
    let options = VideoOptions {
        max_ratio: Some(Number::Float(0.5)),
        max_ratio_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ ratio }}", Value::Int(1))
            .set_parameter("{{ max_ratio }}", Value::Float(0.5))
            .set_code(Video::RATIO_TOO_BIG_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testMaxRatioUsesTwoDecimalsOnly() -> Result<(), Error> {
    let options = VideoOptions {
        max_ratio: Some(Number::Float(1.33)),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_4by3.mp4", options)? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testMinRatioUsesInputMoreDecimals() -> Result<(), Error> {
    let options = VideoOptions {
        min_ratio: Some(Number::Float(4.0 / 3.0)),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_4by3.mp4", options)? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testMaxRatioUsesInputMoreDecimals() -> Result<(), Error> {
    let options = VideoOptions {
        max_ratio: Some(Number::Float(16.0 / 9.0)),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_16by9.mp4", options)? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testSquareNotAllowed() -> Result<(), Error> {
    let options = VideoOptions {
        allow_square: Some(false),
        allow_square_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", Value::Int(2))
            .set_parameter("{{ height }}", Value::Int(2))
            .set_code(Video::SQUARE_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testLandscapeNotAllowed() -> Result<(), Error> {
    let options = VideoOptions {
        allow_landscape: Some(false),
        allow_landscape_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_landscape.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", Value::Int(2))
            .set_parameter("{{ height }}", Value::Int(1))
            .set_code(Video::LANDSCAPE_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testPortraitNotAllowed() -> Result<(), Error> {
    let options = VideoOptions {
        allow_portrait: Some(false),
        allow_portrait_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_portrait.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", Value::Int(1))
            .set_parameter("{{ height }}", Value::Int(2))
            .set_code(Video::PORTRAIT_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testCorrupted() -> Result<(), Error> {
    let options = VideoOptions {
        max_ratio: Some(Number::Int(1)),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_corrupted.mp4", options)? {
        test.build_violation("The video file is corrupted.")
            .set_code(Video::CORRUPTED_VIDEO_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testInvalidMimeType() -> Result<(), Error> {
    let (Some(value), Some(constraint)) = (path("ccc.txt"), video(VideoOptions::default())) else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&value, &constraint)?;

    assert_eq!(constraint.file.mime_types, Value::string("video/*"));

    test.build_violation("This file is not a valid video.")
        .set_parameter("{{ file }}", quoted(&value))
        .set_parameter("{{ type }}", "\"text/plain\"")
        .set_parameter("{{ types }}", "\"video/*\"")
        .set_parameter("{{ name }}", "\"ccc.txt\"")
        .set_code(Video::INVALID_MIME_TYPE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidMimeTypeWithNarrowedSet() -> Result<(), Error> {
    let mime_types: PhpArray = (0_i64..)
        .zip([Value::string("video/mkv"), Value::string("video/mov")])
        .collect();
    let options = VideoOptions {
        file: FileOptions {
            mime_types: Some(Value::Array(mime_types)),
            ..FileOptions::default()
        },
        ..VideoOptions::default()
    };
    let (Some(value), Some(constraint)) = (path("test.mp4"), video(options)) else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&value, &constraint)?;

    test.build_violation(
        "The mime type of the file is invalid ({{ type }}). Allowed mime types are {{ types }}.",
    )
    .set_parameter("{{ file }}", quoted(&value))
    .set_parameter("{{ type }}", "\"video/mp4\"")
    .set_parameter("{{ types }}", "\"video/mkv\", \"video/mov\"")
    .set_parameter("{{ name }}", "\"test.mp4\"")
    .set_code(Video::INVALID_MIME_TYPE_ERROR)
    .assert_raised();
    Ok(())
}

#[test]
fn testUnsupportedCodecWithoutAnyDimensionConstraint() -> Result<(), Error> {
    let options = VideoOptions {
        allowed_codecs: Some(vec![Value::string("vp9")]),
        unsupported_codec_message: message(),
        ..VideoOptions::default()
    };
    let (Some(value), Some(constraint)) = (path("test.mp4"), video(options)) else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&value, &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ codec }}", "h264")
        .set_code(Video::UNSUPPORTED_VIDEO_CODEC_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testUnsupportedContainerWithoutAnyDimensionConstraint() -> Result<(), Error> {
    let options = VideoOptions {
        allowed_containers: Some(vec![Value::string("webm")]),
        unsupported_container_message: message(),
        ..VideoOptions::default()
    };
    let (Some(value), Some(constraint)) = (path("test.mp4"), video(options)) else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&value, &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ container }}", "mov, mp4, m4a, 3gp, 3g2, mj2")
        .set_code(Video::UNSUPPORTED_VIDEO_CONTAINER_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testRotatedVideoUsesDisplayedDimensions() -> Result<(), Error> {
    let options = VideoOptions {
        max_width: Some(1),
        max_width_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_rotated.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", "2")
            .set_parameter("{{ max_width }}", "1")
            .set_code(Video::TOO_WIDE_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testVideoRotatedClockwiseUsesDisplayedDimensions() -> Result<(), Error> {
    let options = VideoOptions {
        max_width: Some(1),
        max_width_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_rotated_clockwise.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", "2")
            .set_parameter("{{ max_width }}", "1")
            .set_code(Video::TOO_WIDE_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testRotatedVideoIsLandscape() -> Result<(), Error> {
    let options = VideoOptions {
        allow_landscape: Some(false),
        allow_landscape_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_rotated.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", "2")
            .set_parameter("{{ height }}", "1")
            .set_code(Video::LANDSCAPE_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testThumbnailNotAllowed() -> Result<(), Error> {
    let options = VideoOptions {
        thumbnail_not_allowed_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_thumbnail.mp4", options)? {
        test.build_violation("myMessage")
            .set_code(Video::THUMBNAIL_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testThumbnailNotAllowedWithAllowedCodec() -> Result<(), Error> {
    let options = VideoOptions {
        allowed_codecs: Some(vec![Value::string("mjpeg")]),
        thumbnail_not_allowed_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_thumbnail.mp4", options)? {
        test.build_violation("myMessage")
            .set_code(Video::THUMBNAIL_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testCoverArtIsIgnored() -> Result<(), Error> {
    if let Some(test) = validate("test_with_cover_art.mp4", VideoOptions::default())? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testCoverArtIsNotValidatedAsTheVideo() -> Result<(), Error> {
    let options = VideoOptions {
        allowed_codecs: Some(vec![Value::string("mjpeg")]),
        unsupported_codec_message: message(),
        ..VideoOptions::default()
    };
    if let Some(test) = validate("test_with_cover_art.mp4", options)? {
        test.build_violation("myMessage")
            .set_parameter("{{ codec }}", "h264")
            .set_code(Video::UNSUPPORTED_VIDEO_CODEC_ERROR)
            .assert_raised();
    }
    Ok(())
}
