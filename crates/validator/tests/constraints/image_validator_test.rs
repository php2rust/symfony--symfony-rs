//! Port of ImageValidatorTest.php.
//!
//! `testCorrupted` is skipped upstream without GD, and the PHP oracle has
//! no GD: `detectCorrupted` is upstream's `LogicException` there, which
//! `detect_corrupted_without_gd` checks.
//!
//! Upstream: symfony/validator Tests/Constraints/ImageValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_validator::constraints::file::FileOptions;
use php2rs_rustfony_validator::constraints::image::{Image, ImageOptions, ImageValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::constraints::file_validator_test_case::{Setup, file_object, fixture};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(ImageValidator))
}

fn image(options: ImageOptions) -> Image {
    match Image::new(options) {
        Ok(image) => image,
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

fn strings(values: &[&str]) -> Value {
    Value::Array(
        (0_i64..)
            .zip(values.iter().map(|v| Value::string(*v)))
            .collect(),
    )
}

/// Validates `$this->image` (test.gif), or another fixture, with one
/// constraint.
fn validate(name: &str, constraint: &Image) -> Result<Option<ConstraintValidatorTestCase>, Error> {
    let Some(value) = path(name) else {
        return Ok(None);
    };
    let mut test = test_case();
    test.validate(&value, constraint)?;
    Ok(Some(test))
}

#[test]
fn testNullIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &image(ImageOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::string(""), &image(ImageOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testValidImage() -> Result<(), Error> {
    if let Some(test) = validate("test.gif", &image(ImageOptions::default()))? {
        test.assert_no_violation();
    }
    Ok(())
}

/// Checks that the logic from `FileValidator` still works.
#[test]
fn testFileNotFound() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(
        &Value::string("foobar"),
        &image(ImageOptions {
            file: FileOptions {
                not_found_message: message(),
                ..FileOptions::default()
            },
            ..ImageOptions::default()
        }),
    )?;

    test.build_violation("myMessage")
        .set_parameter("{{ file }}", "\"foobar\"")
        .set_code(Image::NOT_FOUND_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testValidSize() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        min_width: Some(1),
        max_width: Some(2),
        min_height: Some(1),
        max_height: Some(2),
        ..ImageOptions::default()
    });

    if let Some(test) = validate("test.gif", &constraint)? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testWidthTooSmall() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        min_width: Some(3),
        min_width_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", "2")
            .set_parameter("{{ min_width }}", "3")
            .set_code(Image::TOO_NARROW_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testWidthTooBig() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        max_width: Some(1),
        max_width_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", "2")
            .set_parameter("{{ max_width }}", "1")
            .set_code(Image::TOO_WIDE_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testHeightTooSmall() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        min_height: Some(3),
        min_height_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ height }}", "2")
            .set_parameter("{{ min_height }}", "3")
            .set_code(Image::TOO_LOW_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testHeightTooBig() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        max_height: Some(1),
        max_height_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ height }}", "2")
            .set_parameter("{{ max_height }}", "1")
            .set_code(Image::TOO_HIGH_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testPixelsTooFew() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        min_pixels: Some(Number::Int(5)),
        min_pixels_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ pixels }}", "4")
            .set_parameter("{{ min_pixels }}", "5")
            .set_parameter("{{ height }}", "2")
            .set_parameter("{{ width }}", "2")
            .set_code(Image::TOO_FEW_PIXEL_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testPixelsTooMany() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        max_pixels: Some(Number::Int(3)),
        max_pixels_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ pixels }}", "4")
            .set_parameter("{{ max_pixels }}", "3")
            .set_parameter("{{ height }}", "2")
            .set_parameter("{{ width }}", "2")
            .set_code(Image::TOO_MANY_PIXEL_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testRatioTooSmall() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        min_ratio: Some(Number::Int(2)),
        min_ratio_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ ratio }}", Value::Int(1))
            .set_parameter("{{ min_ratio }}", Value::Int(2))
            .set_code(Image::RATIO_TOO_SMALL_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testRatioTooBig() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        max_ratio: Some(Number::Float(0.5)),
        max_ratio_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ ratio }}", Value::Int(1))
            .set_parameter("{{ max_ratio }}", Value::Float(0.5))
            .set_code(Image::RATIO_TOO_BIG_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testMaxRatioUsesTwoDecimalsOnly() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        max_ratio: Some(Number::Float(1.33)),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test_4by3.gif", &constraint)? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testMinRatioUsesInputMoreDecimals() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        min_ratio: Some(Number::Float(4.0 / 3.0)),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test_4by3.gif", &constraint)? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testMaxRatioUsesInputMoreDecimals() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        max_ratio: Some(Number::Float(16.0 / 9.0)),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test_16by9.gif", &constraint)? {
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testSquareNotAllowed() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        allow_square: Some(false),
        allow_square_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", Value::Int(2))
            .set_parameter("{{ height }}", Value::Int(2))
            .set_code(Image::SQUARE_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testLandscapeNotAllowed() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        allow_landscape: Some(false),
        allow_landscape_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test_landscape.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", Value::Int(2))
            .set_parameter("{{ height }}", Value::Int(1))
            .set_code(Image::LANDSCAPE_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testPortraitNotAllowed() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        allow_portrait: Some(false),
        allow_portrait_message: message(),
        ..ImageOptions::default()
    });
    if let Some(test) = validate("test_portrait.gif", &constraint)? {
        test.build_violation("myMessage")
            .set_parameter("{{ width }}", Value::Int(1))
            .set_parameter("{{ height }}", Value::Int(2))
            .set_code(Image::PORTRAIT_NOT_ALLOWED_ERROR)
            .assert_raised();
    }
    Ok(())
}

/// `testCorrupted` without GD: `detectCorrupted` is a `LogicException`.
#[test]
fn detect_corrupted_without_gd() {
    let constraint = image(ImageOptions {
        detect_corrupted: Some(true),
        corrupted_message: message(),
        ..ImageOptions::default()
    });
    let Some(value) = path("test.gif") else {
        return;
    };
    let mut test = test_case();
    let Err(error) = test.validate(&value, &constraint) else {
        panic!("expected LogicException");
    };
    assert!(matches!(error.class, Class::Logic));
    assert_eq!(
        error.message,
        "Corrupted images detection requires installed and enabled GD extension."
    );
}

#[test]
fn testInvalidMimeType() -> Result<(), Error> {
    let constraint = image(ImageOptions::default());
    let Some(not_an_image) = path("ccc.txt") else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&not_an_image, &constraint)?;

    assert_eq!(constraint.file.mime_types, Value::string("image/*"));

    test.build_violation("This file is not a valid image.")
        .set_parameter("{{ file }}", quoted(&not_an_image))
        .set_parameter("{{ type }}", "\"text/plain\"")
        .set_parameter("{{ types }}", "\"image/*\"")
        .set_parameter("{{ name }}", "\"ccc.txt\"")
        .set_code(Image::INVALID_MIME_TYPE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidMimeTypeWithNarrowedSet() -> Result<(), Error> {
    let constraint = image(ImageOptions {
        file: FileOptions {
            mime_types: Some(strings(&["image/jpeg", "image/png"])),
            ..FileOptions::default()
        },
        ..ImageOptions::default()
    });
    let Some(value) = path("test.gif") else {
        return Ok(());
    };
    let mut test = test_case();
    test.validate(&value, &constraint)?;

    test.build_violation(
        "The mime type of the file is invalid ({{ type }}). Allowed mime types are {{ types }}.",
    )
    .set_parameter("{{ file }}", quoted(&value))
    .set_parameter("{{ type }}", "\"image/gif\"")
    .set_parameter("{{ types }}", "\"image/jpeg\", \"image/png\"")
    .set_parameter("{{ name }}", "\"test.gif\"")
    .set_code(Image::INVALID_MIME_TYPE_ERROR)
    .assert_raised();
    Ok(())
}

/// One `provideSvgWithViolation()` case: the fixture, the constraint, the
/// code and the parameters.
type SvgCase = (
    &'static str,
    ImageOptions,
    &'static str,
    Vec<(&'static str, Value)>,
);

#[expect(clippy::too_many_lines, reason = "upstream's provider, kept whole")]
fn svg_with_violation() -> Vec<SvgCase> {
    let landscape = || ImageOptions {
        allow_landscape: Some(false),
        allow_landscape_message: message(),
        ..ImageOptions::default()
    };
    let size = |width: Value, height: Value| vec![("{{ width }}", width), ("{{ height }}", height)];
    vec![
        // No size svg
        (
            "test_no_size.svg",
            ImageOptions {
                allow_landscape: Some(false),
                size_not_detected_message: message(),
                ..ImageOptions::default()
            },
            Image::SIZE_NOT_DETECTED_ERROR,
            Vec::new(),
        ),
        // Landscape SVG not allowed
        (
            "test_landscape.svg",
            landscape(),
            Image::LANDSCAPE_NOT_ALLOWED_ERROR,
            size(Value::Int(500), Value::Int(200)),
        ),
        // Portrait SVG not allowed
        (
            "test_portrait.svg",
            ImageOptions {
                allow_portrait: Some(false),
                allow_portrait_message: message(),
                ..ImageOptions::default()
            },
            Image::PORTRAIT_NOT_ALLOWED_ERROR,
            size(Value::Int(200), Value::Int(500)),
        ),
        // Square SVG not allowed
        (
            "test_square.svg",
            ImageOptions {
                allow_square: Some(false),
                allow_square_message: message(),
                ..ImageOptions::default()
            },
            Image::SQUARE_NOT_ALLOWED_ERROR,
            size(Value::Int(500), Value::Int(500)),
        ),
        // Landscape with width attribute SVG allowed
        (
            "test_landscape_width.svg",
            landscape(),
            Image::LANDSCAPE_NOT_ALLOWED_ERROR,
            size(Value::Int(600), Value::Int(200)),
        ),
        // Landscape with height attribute SVG not allowed
        (
            "test_landscape_height.svg",
            landscape(),
            Image::LANDSCAPE_NOT_ALLOWED_ERROR,
            size(Value::Int(500), Value::Int(300)),
        ),
        // Landscape with width and height attribute SVG not allowed
        (
            "test_landscape_width_height.svg",
            landscape(),
            Image::LANDSCAPE_NOT_ALLOWED_ERROR,
            size(Value::Int(600), Value::Int(300)),
        ),
        // Landscape with float width and height attribute SVG not allowed
        (
            "test_landscape_float.svg",
            landscape(),
            Image::LANDSCAPE_NOT_ALLOWED_ERROR,
            size(Value::Float(600.5), Value::Float(300.25)),
        ),
        // Landscape with millimeter width and height attribute SVG not allowed
        (
            "test_landscape_mm.svg",
            landscape(),
            Image::LANDSCAPE_NOT_ALLOWED_ERROR,
            size(Value::Int(96), Value::Int(48)),
        ),
        // Landscape with uppercase unit width and height attribute SVG not allowed
        (
            "test_landscape_uppercase_unit.svg",
            landscape(),
            Image::LANDSCAPE_NOT_ALLOWED_ERROR,
            size(Value::Int(96), Value::Int(48)),
        ),
        // SVG Min ratio 2
        (
            "test_square.svg",
            ImageOptions {
                min_ratio: Some(Number::Int(2)),
                min_ratio_message: message(),
                ..ImageOptions::default()
            },
            Image::RATIO_TOO_SMALL_ERROR,
            vec![
                ("{{ ratio }}", Value::string("1")),
                ("{{ min_ratio }}", Value::string("2")),
            ],
        ),
        // SVG Min ratio 0.5
        (
            "test_square.svg",
            ImageOptions {
                max_ratio: Some(Number::Float(0.5)),
                max_ratio_message: message(),
                ..ImageOptions::default()
            },
            Image::RATIO_TOO_BIG_ERROR,
            vec![
                ("{{ ratio }}", Value::string("1")),
                ("{{ max_ratio }}", Value::string("0.5")),
            ],
        ),
    ]
}

#[test]
fn testSvgWithViolation() -> Result<(), Error> {
    for (name, options, violation, parameters) in svg_with_violation() {
        let Some(test) = validate(name, &image(options))? else {
            return Ok(());
        };

        let mut params = PhpArray::new();
        for (key, value) in parameters {
            params.insert(key, value);
        }
        test.build_violation("myMessage")
            .set_code(violation)
            .set_parameters(params)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testSvgWithoutViolation() -> Result<(), Error> {
    let cases = [
        // Landscape SVG allowed
        (
            "test_landscape.svg",
            ImageOptions {
                allow_landscape: Some(true),
                allow_landscape_message: message(),
                ..ImageOptions::default()
            },
        ),
        // Portrait SVG allowed
        (
            "test_portrait.svg",
            ImageOptions {
                allow_portrait: Some(true),
                allow_portrait_message: message(),
                ..ImageOptions::default()
            },
        ),
        // Square SVG allowed
        (
            "test_square.svg",
            ImageOptions {
                allow_square: Some(true),
                allow_square_message: message(),
                ..ImageOptions::default()
            },
        ),
        // SVG Min ratio 1
        (
            "test_square.svg",
            ImageOptions {
                min_ratio: Some(Number::Int(1)),
                min_ratio_message: message(),
                ..ImageOptions::default()
            },
        ),
        // SVG Max ratio 1
        (
            "test_square.svg",
            ImageOptions {
                max_ratio: Some(Number::Int(1)),
                max_ratio_message: message(),
                ..ImageOptions::default()
            },
        ),
    ];
    for (name, options) in cases {
        if let Some(test) = validate(name, &image(options))? {
            test.assert_no_violation();
        }
    }
    Ok(())
}

#[test]
fn testExtensionValid() -> Result<(), Error> {
    for name in ["test.gif", "test.png.gif"] {
        let Some(path) = fixture(name) else {
            return Ok(());
        };
        let constraint = image(ImageOptions {
            file: FileOptions {
                mime_types: Some(Value::Array(PhpArray::new())),
                extensions: Some(strings(&["gif"])),
                extensions_message: message(),
                ..FileOptions::default()
            },
            ..ImageOptions::default()
        });

        let mut test = test_case();
        test.validate(&file_object(&path), &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testExtensionInvalid() -> Result<(), Error> {
    for (name, extension) in [("test.gif", "gif"), ("test.png.gif", "gif")] {
        let Some(path) = fixture(name) else {
            return Ok(());
        };
        let constraint = image(ImageOptions {
            file: FileOptions {
                extensions: Some(strings(&["png", "svg"])),
                extensions_message: message(),
                ..FileOptions::default()
            },
            ..ImageOptions::default()
        });

        let mut test = test_case();
        test.validate(&file_object(&path), &constraint)?;

        let mut params = PhpArray::new();
        params.insert(
            "{{ file }}",
            Value::string(format!("\"{}\"", String::from_utf8_lossy(&path))),
        );
        params.insert("{{ extension }}", Value::string(format!("\"{extension}\"")));
        params.insert("{{ extensions }}", Value::string("\"png\", \"svg\""));
        params.insert("{{ name }}", Value::string(format!("\"{name}\"")));
        test.build_violation("myMessage")
            .set_parameters(params)
            .set_code(Image::INVALID_EXTENSION_ERROR)
            .assert_raised();
    }
    Ok(())
}

#[test]
fn testExtensionAutodetectMimeTypesInvalid() -> Result<(), Error> {
    let Some(path) = fixture("invalid-content.gif") else {
        return Ok(());
    };
    let constraint = image(ImageOptions {
        file: FileOptions {
            mime_types_message: message(),
            extensions: Some(strings(&["gif"])),
            ..FileOptions::default()
        },
        ..ImageOptions::default()
    });

    let mut test = test_case();
    test.validate(&file_object(&path), &constraint)?;

    let mut params = PhpArray::new();
    params.insert(
        "{{ file }}",
        Value::string(format!("\"{}\"", String::from_utf8_lossy(&path))),
    );
    params.insert("{{ name }}", Value::string("\"invalid-content.gif\""));
    params.insert("{{ type }}", Value::string("\"text/plain\""));
    params.insert("{{ types }}", Value::string("\"image/gif\""));
    test.build_violation("myMessage")
        .set_parameters(params)
        .set_code(Image::INVALID_MIME_TYPE_ERROR)
        .assert_raised();
    Ok(())
}

/// Validates a file with `svg` in it: the size that is read is 100x50.
/// Upstream lowers `pcre.backtrack_limit` to show that the patterns do not
/// backtrack; the limit is fixed here.
fn assert_landscape_100x50(svg: &str) -> Result<(), Error> {
    let setup = Setup::new();
    setup.put_contents(svg.as_bytes());
    let mut test = test_case();

    test.validate(
        &Value::String(PhpString::from(setup.path.clone())),
        &image(ImageOptions {
            allow_landscape: Some(false),
            allow_landscape_message: message(),
            ..ImageOptions::default()
        }),
    )?;

    test.build_violation("myMessage")
        .set_parameter("{{ width }}", 100)
        .set_parameter("{{ height }}", 50)
        .set_code(Image::LANDSCAPE_NOT_ALLOWED_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testSvgSizeIsReadAfterLongNumbers() -> Result<(), Error> {
    let digits = "1".repeat(500);
    let half = "1".repeat(250);
    let size = r#"width="100" height="50""#;
    for svg in [
        format!(r#"<svg width="{digits}x"><svg {size}/></svg>"#),
        format!(r#"<svg height="{digits}x"><svg {size}/></svg>"#),
        format!(r#"<svg width="{half}.{half}x"><svg {size}/></svg>"#),
        format!(r#"<svg viewBox="0 0 {digits}x 1"><svg viewBox="0 0 100 50"/></svg>"#),
    ] {
        assert_landscape_100x50(&svg)?;
    }
    Ok(())
}

#[test]
fn testSvgSizeIsReadAfterATagThatIsNotClosed() -> Result<(), Error> {
    let attributes = r#" width="1" height="1" viewBox="0 0 1 1""#.repeat(500);
    assert_landscape_100x50(&format!(
        r#"<svg{attributes}<svg width="100" height="50"/>"#
    ))
}
