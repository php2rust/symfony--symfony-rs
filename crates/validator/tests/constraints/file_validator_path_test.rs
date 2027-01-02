//! Port of FileValidatorPathTest.php: the `FileValidatorTestCase` tests
//! on paths.
//!
//! Upstream: symfony/validator Tests/Constraints/FileValidatorPathTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_validator::constraints::file::{File, FileOptions, FileValidator};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use rstest::rstest;

use crate::constraints::file_validator_test_case::{self as case, GetFile};

/// `getFile($filename)`: the path itself.
const GET_FILE: GetFile = |path| Value::String(PhpString::from(path.to_vec()));

#[test]
fn testNullIsValid() -> Result<(), Error> {
    case::null_is_valid()
}

#[test]
fn testEmptyStringIsValid() -> Result<(), Error> {
    case::empty_string_is_valid()
}

#[test]
fn testExpectsStringCompatibleTypeOrFile() {
    case::expects_string_compatible_type_or_file();
}

#[test]
fn testValidFile() -> Result<(), Error> {
    case::valid_file()
}

#[test]
fn testValidUploadedfile() -> Result<(), Error> {
    case::valid_uploadedfile()
}

#[test]
fn testMaxSizeExceeded() -> Result<(), Error> {
    case::max_size_exceeded(GET_FILE)
}

#[test]
fn testMaxSizeNotExceeded() -> Result<(), Error> {
    case::max_size_not_exceeded(GET_FILE)
}

#[test]
fn testInvalidMaxSize() {
    case::invalid_max_size();
}

#[test]
fn testBinaryFormat() -> Result<(), Error> {
    case::binary_format(GET_FILE)
}

#[test]
fn testBinaryFormatNamed() -> Result<(), Error> {
    case::binary_format_named(GET_FILE)
}

#[test]
fn testValidMimeType() -> Result<(), Error> {
    case::valid_mime_type()
}

#[test]
fn testValidWildcardMimeType() -> Result<(), Error> {
    case::valid_wildcard_mime_type()
}

#[test]
fn testInvalidMimeType() -> Result<(), Error> {
    case::invalid_mime_type()
}

#[test]
fn testInvalidWildcardMimeType() -> Result<(), Error> {
    case::invalid_wildcard_mime_type()
}

#[test]
fn testDisallowEmpty() -> Result<(), Error> {
    case::disallow_empty(GET_FILE)
}

#[test]
fn testUploadedFileError() -> Result<(), Error> {
    case::uploaded_file_error()
}

#[test]
fn testNegativeMaxSize() {
    case::negative_max_size();
}

#[test]
fn testExtensionValid() -> Result<(), Error> {
    case::extension_valid()
}

#[test]
fn testExtensionInvalid() -> Result<(), Error> {
    case::extension_invalid()
}

#[test]
fn testExtensionAutodetectMimeTypesInvalid() -> Result<(), Error> {
    case::extension_autodetect_mime_types_invalid()
}

#[test]
fn testExtensionTypesIncoherent() -> Result<(), Error> {
    case::extension_types_incoherent()
}

#[test]
fn testExtensionsAndMimeTypesWithoutCommonValue() -> Result<(), Error> {
    case::extensions_and_mime_types_without_common_value()
}

#[test]
fn testUploadedFileExtensions() -> Result<(), Error> {
    case::uploaded_file_extensions()
}

#[test]
fn testFilenameMaxLengthIsTooLong() -> Result<(), Error> {
    case::filename_max_length_is_too_long()
}

#[test]
fn testValidCountUnitFilenameMaxLength() -> Result<(), Error> {
    case::valid_count_unit_filename_max_length()
}

#[test]
fn testFilenameCharset() -> Result<(), Error> {
    case::filename_charset()
}

#[test]
fn testFileNotFound() -> Result<(), Error> {
    let constraint = File::new(FileOptions {
        not_found_message: Some("myMessage".to_owned()),
        ..FileOptions::default()
    })?;

    let mut test = ConstraintValidatorTestCase::new(|| Arc::new(FileValidator));
    test.validate(&Value::string("foobar"), &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ file }}", "\"foobar\"")
        .set_code(File::NOT_FOUND_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testUnknownMimeTypeIsInvalid() -> Result<(), Error> {
    case::unknown_mime_type_is_invalid()
}

#[test]
fn testUploadedFileViolationsUseClientOriginalName() -> Result<(), Error> {
    case::uploaded_file_violations_use_client_original_name()
}

#[test]
fn testUploadedFileNotFoundUsesClientOriginalName() -> Result<(), Error> {
    case::uploaded_file_not_found_uses_client_original_name()
}

#[test]
fn testExtensionsAndMimeTypesAreCheckedIndependently() -> Result<(), Error> {
    case::extensions_and_mime_types_are_checked_independently()
}

#[rstest]
#[case::valid_utf8_codepoints_with_ascii_internal_encoding("café.txt".as_bytes(), File::FILENAME_COUNT_CODEPOINTS, true)]
#[case::valid_utf8_graphemes_with_ascii_internal_encoding("café.txt".as_bytes(), File::FILENAME_COUNT_GRAPHEMES, true)]
#[case::invalid_utf8_codepoints_with_latin1_internal_encoding(
    b"\x80\xFF.txt",
    File::FILENAME_COUNT_CODEPOINTS,
    false
)]
#[case::invalid_utf8_graphemes_with_latin1_internal_encoding(
    b"\x80\xFF.txt",
    File::FILENAME_COUNT_GRAPHEMES,
    false
)]
fn testDefaultFilenameCharsetIgnoresMbInternalEncoding(
    #[case] filename: &[u8],
    #[case] count_unit: &str,
    #[case] is_valid: bool,
) -> Result<(), Error> {
    case::default_filename_charset_ignores_mb_internal_encoding(filename, count_unit, is_valid)
}
