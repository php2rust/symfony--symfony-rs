//! Port of FileTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/FileTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_rustfony_validator::constraints::file::{File, FileOptions};
use php2rs_rustfony_validator::exception::Class;

use crate::common::TestResult;

/// `provideValidSizes()`: max size, bytes, binary format.
const VALID_SIZES: &[(&str, i64, bool)] = &[
    ("500", 500, false),
    ("1ki", 1024, true),
    ("1KI", 1024, true),
    ("2k", 2000, false),
    ("2K", 2000, false),
    ("1mi", 1_048_576, true),
    ("1MI", 1_048_576, true),
    ("3m", 3_000_000, false),
    ("3M", 3_000_000, false),
    ("1gi", 1_073_741_824, true),
    ("1GI", 1_073_741_824, true),
    ("2g", 2_000_000_000, false),
    ("2G", 2_000_000_000, false),
    ("4g", 4_000_000_000, false),
    ("4G", 4_000_000_000, false),
];

/// `provideValidSizes()` with the one int max size, `[12300, 12300, false]`.
fn valid_sizes() -> Vec<(Value, i64, bool)> {
    let mut sizes: Vec<(Value, i64, bool)> = VALID_SIZES
        .iter()
        .map(|&(size, bytes, binary)| (Value::string(size), bytes, binary))
        .collect();
    sizes.insert(1, (Value::Int(12300), 12300, false));
    sizes
}

/// `provideInvalidSizes()`.
const INVALID_SIZES: &[&str] = &["+100", "foo", "1Ko", "1kio"];

fn with_max_size(max_size: Value) -> Result<File, php2rs_rustfony_validator::exception::Error> {
    File::new(FileOptions {
        max_size: Some(max_size),
        ..FileOptions::default()
    })
}

#[test]
fn testMaxSize() -> TestResult {
    for (max_size, bytes, binary_format) in valid_sizes() {
        let file = with_max_size(max_size)?;

        assert_eq!(file.max_size(), Some(Number::Int(bytes)));
        assert_eq!(file.binary_format, Some(binary_format));
        assert!(file.isset("maxSize"));
    }
    Ok(())
}

#[test]
fn testMagicIsset() -> TestResult {
    let file = with_max_size(Value::Int(1))?;

    assert!(file.isset("maxSize"));
    assert!(file.isset("groups"));
    assert!(!file.isset("toto"));
    Ok(())
}

#[test]
fn testMaxSizeCanBeSetAfterInitialization() -> TestResult {
    for (max_size, bytes, binary_format) in valid_sizes() {
        let mut file = File::new(FileOptions::default())?;
        file.set_max_size(&max_size)?;

        assert_eq!(file.max_size(), Some(Number::Int(bytes)));
        assert_eq!(file.binary_format, Some(binary_format));
    }
    Ok(())
}

#[test]
fn testInvalidValueForMaxSizeThrowsExceptionAfterInitialization() -> TestResult {
    for &max_size in INVALID_SIZES {
        let mut file = with_max_size(Value::Int(1000))?;

        let Err(error) = file.set_max_size(&Value::string(max_size)) else {
            panic!("expected ConstraintDefinitionException for {max_size}");
        };
        assert!(matches!(error.class, Class::ConstraintDefinition));
    }
    Ok(())
}

#[test]
fn testMaxSizeCannotBeSetToInvalidValueAfterInitialization() -> TestResult {
    for &max_size in INVALID_SIZES {
        let mut file = with_max_size(Value::Int(1000))?;

        let _ = file.set_max_size(&Value::string(max_size));

        assert_eq!(file.max_size(), Some(Number::Int(1000)));
    }
    Ok(())
}

#[test]
fn testFilenameMaxLength() -> TestResult {
    let file = File::new(FileOptions {
        filename_max_length: Some(30),
        ..FileOptions::default()
    })?;
    assert_eq!(file.filename_max_length, Some(30));
    Ok(())
}

#[test]
fn testDefaultFilenameCountUnitIsUsed() -> TestResult {
    let file = File::new(FileOptions::default())?;
    assert_eq!(
        file.filename_count_unit.as_str(),
        File::FILENAME_COUNT_BYTES
    );
    Ok(())
}

#[test]
fn testFilenameCharsetDefaultsToNull() -> TestResult {
    let file = File::new(FileOptions::default())?;
    assert_eq!(file.filename_charset, None);
    Ok(())
}

#[test]
fn testInvalidFilenameCountUnitThrowsException() {
    let Err(error) = File::new(FileOptions {
        filename_count_unit: Some("nonExistentCountUnit".to_owned()),
        ..FileOptions::default()
    }) else {
        panic!("expected InvalidArgumentException");
    };

    assert!(matches!(error.class, Class::InvalidArgument));
    assert_eq!(
        error.message,
        format!(
            "The \"filenameCountUnit\" option must be one of the \"{}::FILENAME_COUNT_*\" constants (\"nonExistentCountUnit\" given).",
            File::CLASS
        )
    );
}

#[test]
fn testInvalidMaxSize() {
    for &max_size in INVALID_SIZES {
        let Err(error) = with_max_size(Value::string(max_size)) else {
            panic!("expected ConstraintDefinitionException for {max_size}");
        };
        assert!(matches!(error.class, Class::ConstraintDefinition));
    }
}

#[test]
fn testBinaryFormat() -> TestResult {
    // provideFormats(): max size, guessed format, binary format.
    let formats: [(Value, Option<bool>, bool); 9] = [
        (Value::Int(100), None, false),
        (Value::Int(100), Some(true), true),
        (Value::Int(100), Some(false), false),
        (Value::string("100K"), None, false),
        (Value::string("100K"), Some(true), true),
        (Value::string("100K"), Some(false), false),
        (Value::string("100Ki"), None, true),
        (Value::string("100Ki"), Some(true), true),
        (Value::string("100Ki"), Some(false), false),
    ];
    for (max_size, guessed_format, binary_format) in formats {
        let file = File::new(FileOptions {
            max_size: Some(max_size),
            binary_format: guessed_format,
            ..FileOptions::default()
        })?;

        assert_eq!(file.binary_format, Some(binary_format));
    }
    Ok(())
}

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("FileDummy");

    let a: File = property_constraint(&metadata, "a");
    assert_eq!(a.max_size(), None);

    let b: File = property_constraint(&metadata, "b");
    assert_eq!(b.max_size(), Some(Number::Int(100)));
    assert_eq!(b.not_found_message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("FileDummy"));

    let c: File = property_constraint(&metadata, "c");
    assert_eq!(c.max_size(), Some(Number::Int(100_000)));
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
    assert_eq!(c.filename_max_length, Some(30));
    assert_eq!(c.filename_charset.as_deref(), Some("ISO-8859-15"));
    assert_eq!(
        c.filename_count_unit.as_str(),
        File::FILENAME_COUNT_CODEPOINTS
    );
}
