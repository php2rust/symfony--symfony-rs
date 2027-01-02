//! Port of FileValidatorTestCase.php: the tests of `FileValidator`, run by
//! `FileValidatorPathTest` and `FileValidatorObjectTest` with their
//! `getFile()`.
//!
//! `setUp()`'s file is `FileValidatorTest` in a directory of its own for
//! each test (upstream's one path in `sys_get_temp_dir()` would be shared
//! by the tests that run at the same time here). The PHPUnit mocks of
//! http-foundation's `File` are [`MockFile`]: an object of that class
//! whose `getPathname()` and `getMimeType()` answer what the test gives,
//! each expected once.
//!
//! Upstream: symfony/validator Tests/Constraints/FileValidatorTestCase.php

use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::numeric::Number;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, path};
use php2rs_rustfony_validator::constraints::file::{
    File, FileOptions, FileValidator, factorize_sizes,
};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use symfony_http_foundation::file::{CLASS as FILE_CLASS, File as FileObject};
use symfony_http_foundation::uploaded_file::UploadedFile;

/// `getFile($filename)`.
pub type GetFile = fn(&[u8]) -> Value;

/// `setUp()`'s file and `tearDown()`.
pub struct Setup {
    dir: PathBuf,
    /// `$this->path`.
    pub path: Vec<u8>,
    file: Option<std::fs::File>,
}

impl Setup {
    /// `$this->path = sys_get_temp_dir().'/FileValidatorTest'`, opened
    /// for writing with one space in it.
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "file-validator-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        if let Err(error) = std::fs::create_dir_all(&dir) {
            panic!("{error}");
        }
        let file_path = dir.join("FileValidatorTest");
        let mut file = match std::fs::File::create(&file_path) {
            Ok(file) => file,
            Err(error) => panic!("{error}"),
        };
        if let Err(error) = file.write_all(b" ") {
            panic!("{error}");
        }
        Self {
            path: path::from_path(&file_path),
            dir,
            file: Some(file),
        }
    }

    fn file_path(&self) -> PathBuf {
        self.dir.join("FileValidatorTest")
    }

    /// `fseek($this->file, $bytesWritten - 1); fwrite($this->file, '0');
    /// fclose($this->file)`: the file is `bytes` long.
    pub fn grow_to(&mut self, bytes: u64) {
        if let Some(mut file) = self.file.take() {
            let written = file
                .seek(SeekFrom::Start(bytes - 1))
                .and_then(|_| file.write_all(b"0"));
            if let Err(error) = written {
                panic!("{error}");
            }
        }
    }

    /// `ftruncate($this->file, 0)`.
    pub fn truncate(&mut self) {
        if let Some(file) = &self.file
            && let Err(error) = file.set_len(0)
        {
            panic!("{error}");
        }
    }

    /// `file_put_contents($this->path, $content)`.
    pub fn put_contents(&self, content: &[u8]) {
        if let Err(error) = std::fs::write(self.file_path(), content) {
            panic!("{error}");
        }
    }

    /// `tempnam(sys_get_temp_dir(), 'file-validator-test-')`.
    pub fn tempnam(&self) -> Vec<u8> {
        let file_path = self.dir.join("file-validator-test-tmp");
        if let Err(error) = std::fs::write(&file_path, b"") {
            panic!("{error}");
        }
        path::from_path(&file_path)
    }

    /// `'"'.$this->path.'"'`.
    pub fn quoted_path(&self) -> String {
        format!("\"{}\"", String::from_utf8_lossy(&self.path))
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        self.file = None;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// `__DIR__.'/Fixtures/'.$name`, or `None` (with a note) when
/// `upstream/` is not fetched.
pub fn fixture(name: &str) -> Option<Vec<u8>> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/validator/Tests/Constraints/Fixtures");
    if !dir.is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return None;
    }
    let path = path::from_path(&dir.join(name));
    Some(path)
}

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(FileValidator))
}

fn file(options: FileOptions) -> File {
    match File::new(options) {
        Ok(file) => file,
        Err(error) => panic!("{error:?}"),
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn message() -> Option<String> {
    Some("myMessage".to_owned())
}

fn strings(values: &[&str]) -> Value {
    Value::Array(
        (0_i64..)
            .zip(values.iter().map(|v| Value::string(*v)))
            .collect(),
    )
}

/// `new \Symfony\Component\HttpFoundation\File\File($path)`.
pub fn file_object(path: &[u8]) -> Value {
    match FileObject::new(path.to_vec(), true) {
        Ok(file) => Value::new_object(file),
        Err(error) => panic!("{error:?}"),
    }
}

/// `new UploadedFile($path, $originalName, $mimeType, $error, $test)`.
fn uploaded_file(
    path: &[u8],
    original_name: &[u8],
    mime_type: Option<&str>,
    error: Option<i64>,
) -> Value {
    match UploadedFile::new(
        path.to_vec(),
        PhpString::from(original_name.to_vec()),
        mime_type.map(PhpString::from),
        error,
        true,
    ) {
        Ok(file) => Value::new_object(file),
        Err(error) => panic!("{error:?}"),
    }
}

/// A PHPUnit mock of http-foundation's `File`: `getPathname()` and
/// `getMimeType()` answer the given values; other methods answer `null`.
#[derive(Debug)]
pub struct MockFile {
    pathname: Vec<u8>,
    mime_type: Option<&'static str>,
    calls: Mutex<Vec<String>>,
}

impl MockFile {
    fn new(pathname: &[u8], mime_type: Option<&'static str>) -> Arc<Self> {
        Arc::new(Self {
            pathname: pathname.to_vec(),
            mime_type,
            calls: Mutex::new(Vec::new()),
        })
    }

    /// `expects($this->once())` on `method`.
    fn assert_called_once(&self, method: &str) {
        let calls = match self.calls.lock() {
            Ok(calls) => calls,
            Err(poisoned) => poisoned.into_inner(),
        };
        let count = calls.iter().filter(|c| c.as_str() == method).count();
        assert_eq!(count, 1, "{method}() was called {count} time(s), not once");
    }
}

impl PhpObject for MockFile {
    fn class(&self) -> &'static str {
        "MockObject_File"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [FILE_CLASS, "SplFileInfo", "Stringable"]
            .iter()
            .any(|parent| parent.eq_ignore_ascii_case(class))
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match self.calls.lock() {
            Ok(mut calls) => calls.push(name.to_owned()),
            Err(poisoned) => poisoned.into_inner().push(name.to_owned()),
        }
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getpathname" => Value::String(PhpString::from(self.pathname.clone())),
            "getmimetype" => self.mime_type.map_or(Value::Null, Value::string),
            _ => Value::Null,
        }))
    }
}

/// `testNullIsValid`.
pub fn null_is_valid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::Null, &file(FileOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

/// `testEmptyStringIsValid`.
pub fn empty_string_is_valid() -> Result<(), Error> {
    let mut test = test_case();
    test.validate(&Value::string(""), &file(FileOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

/// `testExpectsStringCompatibleTypeOrFile`.
pub fn expects_string_compatible_type_or_file() {
    let mut test = test_case();
    let result = test.validate(
        &Value::new_object(StdClass::from_array(PhpArray::new())),
        &file(FileOptions::default()),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

/// `testValidFile`.
pub fn valid_file() -> Result<(), Error> {
    let setup = Setup::new();
    let mut test = test_case();
    test.validate(
        &Value::String(PhpString::from(setup.path.clone())),
        &file(FileOptions::default()),
    )?;
    test.assert_no_violation();
    Ok(())
}

/// `testValidUploadedfile`.
pub fn valid_uploadedfile() -> Result<(), Error> {
    let setup = Setup::new();
    setup.put_contents(b"1");
    let uploaded = uploaded_file(&setup.path, b"originalName", None, None);
    let mut test = test_case();
    test.validate(&uploaded, &file(FileOptions::default()))?;
    test.assert_no_violation();
    Ok(())
}

/// `provideMaxSizeExceededTests()`: bytes written, limit, size as
/// string, limit as string, suffix. A limit that is a number is an int.
const MAX_SIZE_EXCEEDED: &[(u64, &str, &str, &str, &str, bool)] = &[
    // limit in bytes
    (1001, "1000", "1001", "1000", "bytes", true),
    (1004, "1000", "1004", "1000", "bytes", true),
    (1005, "1000", "1.01", "1", "kB", true),
    (1_000_001, "1000000", "1000001", "1000000", "bytes", true),
    (1_004_999, "1000000", "1005", "1000", "kB", true),
    (1_005_000, "1000000", "1.01", "1", "MB", true),
    // limit in kB
    (1001, "1k", "1001", "1000", "bytes", false),
    (1004, "1k", "1004", "1000", "bytes", false),
    (1005, "1k", "1.01", "1", "kB", false),
    (1_000_001, "1000k", "1000001", "1000000", "bytes", false),
    (1_004_999, "1000k", "1005", "1000", "kB", false),
    (1_005_000, "1000k", "1.01", "1", "MB", false),
    // limit in MB
    (1_000_001, "1M", "1000001", "1000000", "bytes", false),
    (1_004_999, "1M", "1005", "1000", "kB", false),
    (1_005_000, "1M", "1.01", "1", "MB", false),
    // limit in KiB
    (1025, "1Ki", "1025", "1024", "bytes", false),
    (1029, "1Ki", "1029", "1024", "bytes", false),
    (1030, "1Ki", "1.01", "1", "KiB", false),
    (1_048_577, "1024Ki", "1048577", "1048576", "bytes", false),
    (1_053_818, "1024Ki", "1029.12", "1024", "KiB", false),
    (1_053_819, "1024Ki", "1.01", "1", "MiB", false),
    // limit in MiB
    (1_048_577, "1Mi", "1048577", "1048576", "bytes", false),
    (1_053_818, "1Mi", "1029.12", "1024", "KiB", false),
    (1_053_819, "1Mi", "1.01", "1", "MiB", false),
    // $limit < $coef, @see FileValidator::factorizeSizes()
    (169_632, "100k", "169.63", "100", "kB", false),
    (1_000_001, "990k", "1000", "990", "kB", false),
    (123, "80", "123", "80", "bytes", false),
];

/// A provider's limit: an int, or a string.
fn limit(limit: &str, is_int: bool) -> Value {
    if is_int {
        Value::Int(limit.parse().unwrap_or_default())
    } else {
        Value::string(limit)
    }
}

/// `testMaxSizeExceeded`.
pub fn max_size_exceeded(get_file: GetFile) -> Result<(), Error> {
    for &(bytes_written, max_size, size_as_string, limit_as_string, suffix, is_int) in
        MAX_SIZE_EXCEEDED
    {
        let mut setup = Setup::new();
        setup.grow_to(bytes_written);

        let constraint = file(FileOptions {
            max_size: Some(limit(max_size, is_int)),
            max_size_message: message(),
            ..FileOptions::default()
        });

        let mut test = test_case();
        test.validate(&get_file(&setup.path), &constraint)?;

        test.build_violation("myMessage")
            .set_parameter("{{ limit }}", limit_as_string)
            .set_parameter("{{ size }}", size_as_string)
            .set_parameter("{{ suffix }}", suffix)
            .set_parameter("{{ file }}", setup.quoted_path())
            .set_parameter("{{ name }}", "\"FileValidatorTest\"")
            .set_code(File::TOO_LARGE_ERROR)
            .assert_raised();
    }
    Ok(())
}

/// `provideMaxSizeNotExceededTests()`.
const MAX_SIZE_NOT_EXCEEDED: &[(u64, &str, bool)] = &[
    // 0 has no effect
    (100, "0", true),
    // limit in bytes
    (1000, "1000", true),
    (1_000_000, "1000000", true),
    // limit in kB
    (1000, "1k", false),
    (1_000_000, "1000k", false),
    // limit in MB
    (1_000_000, "1M", false),
    // limit in KiB
    (1024, "1Ki", false),
    (1_048_576, "1024Ki", false),
    // limit in MiB
    (1_048_576, "1Mi", false),
];

/// `testMaxSizeNotExceeded`.
pub fn max_size_not_exceeded(get_file: GetFile) -> Result<(), Error> {
    for &(bytes_written, max_size, is_int) in MAX_SIZE_NOT_EXCEEDED {
        let mut setup = Setup::new();
        setup.grow_to(bytes_written);

        let constraint = file(FileOptions {
            max_size: Some(limit(max_size, is_int)),
            max_size_message: message(),
            ..FileOptions::default()
        });

        let mut test = test_case();
        test.validate(&get_file(&setup.path), &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `testInvalidMaxSize`.
pub fn invalid_max_size() {
    let result = File::new(FileOptions {
        max_size: Some(Value::string("1abc")),
        ..FileOptions::default()
    });
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::ConstraintDefinition)
    ));
}

/// One `provideBinaryFormatTests()` case: bytes written (`ceil()` done),
/// limit, limit is an int, binary format, size as string, limit as
/// string, suffix.
type BinaryFormatCase = (
    u64,
    &'static str,
    bool,
    Option<bool>,
    &'static str,
    &'static str,
    &'static str,
);

/// `provideBinaryFormatTests()`.
const BINARY_FORMATS: &[BinaryFormatCase] = &[
    (11, "10", true, None, "11", "10", "bytes"),
    (11, "10", true, Some(true), "11", "10", "bytes"),
    (11, "10", true, Some(false), "11", "10", "bytes"),
    // round(size) == 1.01kB, limit == 1kB
    (1010, "1000", true, None, "1.01", "1", "kB"),
    (1010, "1k", false, None, "1.01", "1", "kB"),
    (1035, "1Ki", false, None, "1.01", "1", "KiB"),
    (1035, "1024", true, Some(true), "1.01", "1", "KiB"),
    (1_034_240, "1024k", false, Some(true), "1010", "1000", "KiB"),
    (1035, "1Ki", false, Some(true), "1.01", "1", "KiB"),
    (1010, "1000", true, Some(false), "1.01", "1", "kB"),
    (1010, "1k", false, Some(false), "1.01", "1", "kB"),
    (10_343, "10Ki", false, Some(false), "10.34", "10.24", "kB"),
];

/// `testBinaryFormat`.
pub fn binary_format(get_file: GetFile) -> Result<(), Error> {
    for &(
        bytes_written,
        max_size,
        is_int,
        binary_format,
        size_as_string,
        limit_as_string,
        suffix,
    ) in BINARY_FORMATS
    {
        let mut setup = Setup::new();
        setup.grow_to(bytes_written);

        let constraint = file(FileOptions {
            max_size: Some(limit(max_size, is_int)),
            binary_format,
            max_size_message: message(),
            ..FileOptions::default()
        });

        let mut test = test_case();
        test.validate(&get_file(&setup.path), &constraint)?;

        test.build_violation("myMessage")
            .set_parameter("{{ limit }}", limit_as_string)
            .set_parameter("{{ size }}", size_as_string)
            .set_parameter("{{ suffix }}", suffix)
            .set_parameter("{{ file }}", setup.quoted_path())
            .set_parameter("{{ name }}", "\"FileValidatorTest\"")
            .set_code(File::TOO_LARGE_ERROR)
            .assert_raised();
    }
    Ok(())
}

/// `testBinaryFormatNamed`.
pub fn binary_format_named(get_file: GetFile) -> Result<(), Error> {
    let mut setup = Setup::new();
    setup.grow_to(11);

    let constraint = file(FileOptions {
        max_size: Some(Value::Int(10)),
        binary_format: Some(true),
        max_size_message: message(),
        ..FileOptions::default()
    });

    let mut test = test_case();
    test.validate(&get_file(&setup.path), &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ limit }}", "10")
        .set_parameter("{{ size }}", "11")
        .set_parameter("{{ suffix }}", "bytes")
        .set_parameter("{{ file }}", setup.quoted_path())
        .set_parameter("{{ name }}", "\"FileValidatorTest\"")
        .set_code(File::TOO_LARGE_ERROR)
        .assert_raised();
    Ok(())
}

/// The mock-file tests: validates a [`MockFile`] of `$this->path` whose
/// MIME type is `mime_type`, and checks each mocked method ran once.
fn validate_mock(
    test: &mut ConstraintValidatorTestCase,
    setup: &Setup,
    mime_type: impl Into<Option<&'static str>>,
    constraint: &File,
) -> Result<(), Error> {
    let mock = MockFile::new(&setup.path, mime_type.into());
    test.validate(&Value::Object(mock.clone()), constraint)?;
    mock.assert_called_once("getPathname");
    mock.assert_called_once("getMimeType");
    Ok(())
}

/// `testValidMimeType`.
pub fn valid_mime_type() -> Result<(), Error> {
    let setup = Setup::new();
    let mut test = test_case();
    let constraint = file(FileOptions {
        mime_types: Some(strings(&["image/png", "image/jpg"])),
        ..FileOptions::default()
    });
    validate_mock(&mut test, &setup, "image/jpg", &constraint)?;
    test.assert_no_violation();
    Ok(())
}

/// `testValidWildcardMimeType`.
pub fn valid_wildcard_mime_type() -> Result<(), Error> {
    let setup = Setup::new();
    let mut test = test_case();
    let constraint = file(FileOptions {
        mime_types: Some(strings(&["image/*"])),
        ..FileOptions::default()
    });
    validate_mock(&mut test, &setup, "image/jpg", &constraint)?;
    test.assert_no_violation();
    Ok(())
}

/// `testInvalidMimeType`.
pub fn invalid_mime_type() -> Result<(), Error> {
    let setup = Setup::new();
    let mut test = test_case();
    let constraint = file(FileOptions {
        mime_types: Some(strings(&["image/png", "image/jpg"])),
        mime_types_message: message(),
        ..FileOptions::default()
    });
    validate_mock(&mut test, &setup, "application/pdf", &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ type }}", "\"application/pdf\"")
        .set_parameter("{{ types }}", "\"image/png\", \"image/jpg\"")
        .set_parameter("{{ file }}", setup.quoted_path())
        .set_parameter("{{ name }}", "\"FileValidatorTest\"")
        .set_code(File::INVALID_MIME_TYPE_ERROR)
        .assert_raised();
    Ok(())
}

/// `testInvalidWildcardMimeType`.
pub fn invalid_wildcard_mime_type() -> Result<(), Error> {
    let setup = Setup::new();
    let mut test = test_case();
    let constraint = file(FileOptions {
        mime_types: Some(strings(&["image/*", "image/jpg"])),
        mime_types_message: message(),
        ..FileOptions::default()
    });
    validate_mock(&mut test, &setup, "application/pdf", &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ type }}", "\"application/pdf\"")
        .set_parameter("{{ types }}", "\"image/*\", \"image/jpg\"")
        .set_parameter("{{ file }}", setup.quoted_path())
        .set_parameter("{{ name }}", "\"FileValidatorTest\"")
        .set_code(File::INVALID_MIME_TYPE_ERROR)
        .assert_raised();
    Ok(())
}

/// `testUnknownMimeTypeIsInvalid`.
pub fn unknown_mime_type_is_invalid() -> Result<(), Error> {
    let setup = Setup::new();
    let mut test = test_case();
    let constraint = file(FileOptions {
        mime_types: Some(strings(&["image/*", "image/jpg"])),
        mime_types_message: message(),
        ..FileOptions::default()
    });
    validate_mock(&mut test, &setup, None, &constraint)?;

    test.build_violation("myMessage")
        .set_parameter("{{ type }}", "null")
        .set_parameter("{{ types }}", "\"image/*\", \"image/jpg\"")
        .set_parameter("{{ file }}", setup.quoted_path())
        .set_parameter("{{ name }}", "\"FileValidatorTest\"")
        .set_code(File::INVALID_MIME_TYPE_ERROR)
        .assert_raised();
    Ok(())
}

/// A row of `provideUploadedFileViolations()`: options, content, code and
/// parameters.
type UploadedFileViolation = (
    FileOptions,
    &'static [u8],
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// `testUploadedFileViolationsUseClientOriginalName`.
pub fn uploaded_file_violations_use_client_original_name() -> Result<(), Error> {
    let digits: &[u8] = b"01234567890";
    let cases: [UploadedFileViolation; 4] = [
        // empty
        (
            FileOptions {
                disallow_empty_message: message(),
                ..FileOptions::default()
            },
            b"",
            File::EMPTY_ERROR,
            &[],
        ),
        // too large
        (
            FileOptions {
                max_size: Some(Value::Int(10)),
                max_size_message: message(),
                ..FileOptions::default()
            },
            digits,
            File::TOO_LARGE_ERROR,
            &[
                ("{{ size }}", "11"),
                ("{{ limit }}", "10"),
                ("{{ suffix }}", "bytes"),
            ],
        ),
        // mime type
        (
            FileOptions {
                mime_types: Some(strings(&["image/gif"])),
                mime_types_message: message(),
                ..FileOptions::default()
            },
            digits,
            File::INVALID_MIME_TYPE_ERROR,
            &[
                ("{{ type }}", "\"text/plain\""),
                ("{{ types }}", "\"image/gif\""),
            ],
        ),
        // extension
        (
            FileOptions {
                extensions: Some(strings(&["gif"])),
                extensions_message: message(),
                ..FileOptions::default()
            },
            digits,
            File::INVALID_EXTENSION_ERROR,
            &[
                ("{{ extension }}", "\"txt\""),
                ("{{ extensions }}", "\"gif\""),
            ],
        ),
    ];
    for (options, content, code, parameters) in cases {
        let setup = Setup::new();
        setup.put_contents(content);
        let mut test = test_case();

        test.validate(
            &uploaded_file(&setup.path, b"originalName.txt", None, None),
            &file(options),
        )?;

        let mut violation = test.build_violation("myMessage");
        for &(key, value) in parameters {
            violation = violation.set_parameter(key, value);
        }
        violation
            .set_parameter("{{ file }}", "\"originalName.txt\"")
            .set_parameter("{{ name }}", "\"originalName.txt\"")
            .set_code(code)
            .assert_raised();
    }
    Ok(())
}

/// `testUploadedFileNotFoundUsesClientOriginalName`.
pub fn uploaded_file_not_found_uses_client_original_name() -> Result<(), Error> {
    let setup = Setup::new();
    let uploaded = uploaded_file(&setup.path, b"originalName.txt", None, None);
    drop(setup);
    let mut test = test_case();

    test.validate(
        &uploaded,
        &file(FileOptions {
            not_found_message: message(),
            ..FileOptions::default()
        }),
    )?;

    test.build_violation("myMessage")
        .set_parameter("{{ file }}", "\"originalName.txt\"")
        .set_code(File::NOT_FOUND_ERROR)
        .assert_raised();
    Ok(())
}

/// `testDisallowEmpty`.
pub fn disallow_empty(get_file: GetFile) -> Result<(), Error> {
    let mut setup = Setup::new();
    setup.truncate();

    let mut test = test_case();
    test.validate(
        &get_file(&setup.path),
        &file(FileOptions {
            disallow_empty_message: message(),
            ..FileOptions::default()
        }),
    )?;

    test.build_violation("myMessage")
        .set_parameter("{{ file }}", setup.quoted_path())
        .set_parameter("{{ name }}", "\"FileValidatorTest\"")
        .set_code(File::EMPTY_ERROR)
        .assert_raised();
    Ok(())
}

/// The message option of `uploadedFileErrorProvider()`'s cases.
#[derive(Clone, Copy)]
enum UploadMessage {
    FormSize,
    Partial,
    NoFile,
    NoTmpDir,
    CantWrite,
    Extension,
    IniSize,
}

fn upload_message_options(message_option: UploadMessage, max_size: Option<&str>) -> FileOptions {
    let mut options = FileOptions {
        max_size: max_size.map(Value::string),
        ..FileOptions::default()
    };
    let slot = match message_option {
        UploadMessage::FormSize => &mut options.upload_form_size_error_message,
        UploadMessage::Partial => &mut options.upload_partial_error_message,
        UploadMessage::NoFile => &mut options.upload_no_file_error_message,
        UploadMessage::NoTmpDir => &mut options.upload_no_tmp_dir_error_message,
        UploadMessage::CantWrite => &mut options.upload_cant_write_error_message,
        UploadMessage::Extension => &mut options.upload_extension_error_message,
        UploadMessage::IniSize => &mut options.upload_ini_size_error_message,
    };
    *slot = message();
    options
}

/// One `uploadedFileErrorProvider()` case: the error, the message
/// option, the parameters and the max size.
type UploadErrorCase = (
    i64,
    UploadMessage,
    Vec<(&'static str, Value)>,
    Option<&'static str>,
);

/// `testUploadedFileError`, over `uploadedFileErrorProvider()`.
pub fn uploaded_file_error() -> Result<(), Error> {
    // UPLOAD_ERR_* values
    let simple = [
        (2, UploadMessage::FormSize),
        (3, UploadMessage::Partial),
        (4, UploadMessage::NoFile),
        (6, UploadMessage::NoTmpDir),
        (7, UploadMessage::CantWrite),
        (8, UploadMessage::Extension),
    ];
    let mut cases: Vec<UploadErrorCase> = simple
        .into_iter()
        .map(|(error, message_option)| (error, message_option, Vec::new(), None))
        .collect();

    // when no maxSize is specified on constraint, it should use the ini value
    let max_filesize = UploadedFile::get_max_filesize();
    #[expect(clippy::cast_precision_loss, reason = "PHP's int / int")]
    let in_mib = match max_filesize {
        Number::Int(bytes) if bytes % 1_048_576 == 0 => Value::Int(bytes / 1_048_576),
        Number::Int(bytes) => Value::Float(bytes as f64 / 1_048_576.0),
        Number::Float(bytes) => Value::Float(bytes / 1_048_576.0),
    };
    cases.push((
        1,
        UploadMessage::IniSize,
        vec![
            ("{{ limit }}", in_mib),
            ("{{ suffix }}", Value::string("MiB")),
        ],
        None,
    ));

    // it should use the smaller limitation (maxSize option in this case)
    cases.push((
        1,
        UploadMessage::IniSize,
        vec![
            ("{{ limit }}", Value::Int(1)),
            ("{{ suffix }}", Value::string("bytes")),
        ],
        Some("1"),
    ));

    // FileValidator::factorizeSizes() formats the max file size
    let (_, limit, suffix) = factorize_sizes(0, max_filesize, false);

    // it correctly parses the maxSize option and not only uses simple string comparison
    // 1000G should be bigger than the ini value
    cases.push((
        1,
        UploadMessage::IniSize,
        vec![
            ("{{ limit }}", Value::string(limit)),
            ("{{ suffix }}", Value::string(suffix)),
        ],
        Some("1000G"),
    ));

    cases.push((
        1,
        UploadMessage::IniSize,
        vec![
            ("{{ limit }}", Value::string("100")),
            ("{{ suffix }}", Value::string("kB")),
        ],
        Some("100K"),
    ));

    for (error, message_option, parameters, max_size) in cases {
        let setup = Setup::new();
        let uploaded = uploaded_file(&setup.tempnam(), b"originalName", Some("mime"), Some(error));
        let constraint = file(upload_message_options(message_option, max_size));

        let mut test = test_case();
        test.validate(&uploaded, &constraint)?;

        let mut params = PhpArray::new();
        for (key, value) in parameters {
            params.insert(key, value);
        }
        test.build_violation("myMessage")
            .set_parameters(params)
            .set_code(&error.to_string())
            .assert_raised();
    }
    Ok(())
}

/// `testNegativeMaxSize`.
pub fn negative_max_size() {
    let mut constraint = file(FileOptions::default());

    let Err(error) = constraint.set_max_size(&Value::Int(-1)) else {
        panic!("expected ConstraintDefinitionException");
    };
    assert!(matches!(error.class, Class::ConstraintDefinition));
    assert_eq!(error.message, "\"-1\" is not a valid maximum size.");
}

/// `testExtensionValid`, over `providerValidExtension()`.
pub fn extension_valid() -> Result<(), Error> {
    for name in [
        "test.gif",
        "test.png.gif",
        "ccc.txt",
        "uppercased-extension.TXT",
    ] {
        let Some(path) = fixture(name) else {
            return Ok(());
        };
        let value = file_object(&path);

        let constraint = file(FileOptions {
            mime_types: Some(Value::Array(PhpArray::new())),
            extensions: Some(strings(&["gif", "txt"])),
            extensions_message: message(),
            ..FileOptions::default()
        });

        let mut test = test_case();
        test.validate(&value, &constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `testExtensionInvalid`, over `provideInvalidExtension()`.
pub fn extension_invalid() -> Result<(), Error> {
    for (name, extension) in [("test.gif", "gif"), ("test.png.gif", "gif"), ("bar", "")] {
        let Some(path) = fixture(name) else {
            return Ok(());
        };
        let value = file_object(&path);

        let constraint = file(FileOptions {
            extensions: Some(strings(&["png", "svg"])),
            extensions_message: message(),
            ..FileOptions::default()
        });

        let mut test = test_case();
        test.validate(&value, &constraint)?;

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
            .set_code(File::INVALID_EXTENSION_ERROR)
            .assert_raised();
    }
    Ok(())
}

/// The violation of the `invalid-content.gif` and `test.gif` tests.
fn assert_mime_type_violation(
    test: &ConstraintValidatorTestCase,
    path: &[u8],
    name: &str,
    mime_type: &str,
    mime_types: &str,
) {
    let mut params = PhpArray::new();
    params.insert(
        "{{ file }}",
        Value::string(format!("\"{}\"", String::from_utf8_lossy(path))),
    );
    params.insert("{{ name }}", Value::string(format!("\"{name}\"")));
    params.insert("{{ type }}", Value::string(format!("\"{mime_type}\"")));
    params.insert("{{ types }}", Value::string(mime_types));
    test.build_violation("myMessage")
        .set_parameters(params)
        .set_code(File::INVALID_MIME_TYPE_ERROR)
        .assert_raised();
}

/// `testExtensionAutodetectMimeTypesInvalid`.
pub fn extension_autodetect_mime_types_invalid() -> Result<(), Error> {
    let Some(path) = fixture("invalid-content.gif") else {
        return Ok(());
    };
    let value = file_object(&path);

    let constraint = file(FileOptions {
        mime_types_message: message(),
        extensions: Some(strings(&["gif"])),
        ..FileOptions::default()
    });

    let mut test = test_case();
    test.validate(&value, &constraint)?;

    assert_mime_type_violation(
        &test,
        &path,
        "invalid-content.gif",
        "text/plain",
        "\"image/gif\"",
    );
    Ok(())
}

/// `testExtensionTypesIncoherent`.
pub fn extension_types_incoherent() -> Result<(), Error> {
    let Some(path) = fixture("invalid-content.gif") else {
        return Ok(());
    };
    let value = file_object(&path);

    let constraint = file(FileOptions {
        mime_types_message: message(),
        extensions: Some(strings(&["gif", "txt"])),
        ..FileOptions::default()
    });

    let mut test = test_case();
    test.validate(&value, &constraint)?;

    assert_mime_type_violation(
        &test,
        &path,
        "invalid-content.gif",
        "text/plain",
        "\"image/gif\"",
    );
    Ok(())
}

/// `testExtensionsAndMimeTypesWithoutCommonValue`.
pub fn extensions_and_mime_types_without_common_value() -> Result<(), Error> {
    let Some(path) = fixture("test.gif") else {
        return Ok(());
    };
    let value = file_object(&path);

    let constraint = file(FileOptions {
        mime_types: Some(strings(&["application/pdf"])),
        mime_types_message: message(),
        extensions: Some(strings(&["gif"])),
        ..FileOptions::default()
    });

    let mut test = test_case();
    test.validate(&value, &constraint)?;

    assert_mime_type_violation(&test, &path, "test.gif", "image/gif", "\"application/pdf\"");
    Ok(())
}

/// `testUploadedFileExtensions`.
pub fn uploaded_file_extensions() -> Result<(), Error> {
    let Some(path) = fixture("bar") else {
        return Ok(());
    };
    let value = uploaded_file(&path, b"bar.txt", Some("text/plain"), Some(0));

    let constraint = file(FileOptions {
        mime_types_message: message(),
        extensions: Some(strings(&["txt"])),
        ..FileOptions::default()
    });

    let mut test = test_case();
    test.validate(&value, &constraint)?;
    test.assert_no_violation();
    Ok(())
}

/// `testFilenameMaxLengthIsTooLong`, over
/// `provideFilenameMaxLengthIsTooLong()`.
pub fn filename_max_length_is_too_long() -> Result<(), Error> {
    let cases: [(FileOptions, &str, &str); 4] = [
        // Codepoints and UTF-8 : default
        (
            FileOptions {
                filename_max_length: Some(30),
                ..FileOptions::default()
            },
            "myFileWithATooLongOriginalFileName",
            "The filename is too long. It should have {{ filename_max_length }} character or less.|The filename is too long. It should have {{ filename_max_length }} characters or less.",
        ),
        // Codepoints and UTF-8: custom error message
        (
            FileOptions {
                filename_max_length: Some(20),
                filename_too_long_message: message(),
                ..FileOptions::default()
            },
            "myFileWithATooLongOriginalFileName",
            "myMessage",
        ),
        // Graphemes
        (
            FileOptions {
                filename_max_length: Some(1),
                filename_count_unit: Some(File::FILENAME_COUNT_GRAPHEMES.to_owned()),
                filename_too_long_message: message(),
                ..FileOptions::default()
            },
            "A\u{0300}A\u{0300}",
            "myMessage",
        ),
        // Bytes
        (
            FileOptions {
                filename_max_length: Some(5),
                filename_count_unit: Some(File::FILENAME_COUNT_BYTES.to_owned()),
                filename_too_long_message: message(),
                ..FileOptions::default()
            },
            "A\u{0300}A\u{0300}",
            "myMessage",
        ),
    ];

    for (options, filename, message_violation) in cases {
        let setup = Setup::new();
        setup.put_contents(b"1");
        let constraint = file(options);
        let max_length = constraint.filename_max_length.unwrap_or_default();

        let uploaded = uploaded_file(&setup.path, filename.as_bytes(), None, None);
        let mut test = test_case();
        test.validate(&uploaded, &constraint)?;

        let mut params = PhpArray::new();
        params.insert("{{ filename_max_length }}", Value::Int(max_length));
        test.build_violation(message_violation)
            .set_parameters(params)
            .set_code(File::FILENAME_TOO_LONG)
            .set_plural(max_length)
            .assert_raised();
    }
    Ok(())
}

/// `testValidCountUnitFilenameMaxLength`, over `provideFilenameCountUnit()`.
pub fn valid_count_unit_filename_max_length() -> Result<(), Error> {
    for (max_length, count_unit) in [
        (1, File::FILENAME_COUNT_GRAPHEMES),
        (2, File::FILENAME_COUNT_CODEPOINTS),
        (3, File::FILENAME_COUNT_BYTES),
    ] {
        let setup = Setup::new();
        setup.put_contents(b"1");

        let uploaded = uploaded_file(&setup.path, "A\u{0300}".as_bytes(), None, None);
        let mut test = test_case();
        test.validate(
            &uploaded,
            &file(FileOptions {
                filename_max_length: Some(max_length),
                filename_count_unit: Some(count_unit.to_owned()),
                ..FileOptions::default()
            }),
        )?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `testFilenameCharset`, over `provideFilenameCharset()`.
pub fn filename_charset() -> Result<(), Error> {
    let cases: [(&[u8], &str, bool); 4] = [
        ("é".as_bytes(), "utf8", true),
        (b"\xE9", "CP1252", true),
        (b"\xE9", "XXX", false),
        (b"\xE9", "utf8", false),
    ];
    for (filename, charset, is_valid) in cases {
        let setup = Setup::new();
        setup.put_contents(b"1");

        let uploaded = uploaded_file(&setup.path, filename, None, None);
        let mut test = test_case();
        test.validate(
            &uploaded,
            &file(FileOptions {
                filename_charset: Some(charset.to_owned()),
                filename_charset_message: message(),
                ..FileOptions::default()
            }),
        )?;

        if is_valid {
            test.assert_no_violation();
        } else {
            let mut quoted = b"\"".to_vec();
            quoted.extend_from_slice(filename);
            quoted.push(b'"');
            test.build_violation("myMessage")
                .set_parameter("{{ name }}", Value::String(PhpString::from(quoted)))
                .set_parameter("{{ charset }}", charset)
                .set_code(File::FILENAME_INVALID_CHARACTERS)
                .assert_raised();
        }
    }
    Ok(())
}

/// `testExtensionsAndMimeTypesAreCheckedIndependently`.
pub fn extensions_and_mime_types_are_checked_independently() -> Result<(), Error> {
    let setup = Setup::new();
    let csv = setup.file_path().with_extension("csv");
    if let Err(error) = std::fs::write(&csv, "plain text") {
        panic!("{error}");
    }

    let mut test = test_case();
    test.validate(
        &file_object(&path::from_path(&csv)),
        &file(FileOptions {
            extensions: Some(strings(&["csv"])),
            mime_types: Some(strings(&["text/csv", "text/plain"])),
            ..FileOptions::default()
        }),
    )?;
    test.assert_no_violation();
    Ok(())
}

/// `testDefaultFilenameCharsetIgnoresMbInternalEncoding`, for one case of
/// `provideDefaultFilenameCharsetWithInternalEncoding()`. The port has no
/// `mb_internal_encoding()`: the default charset is always UTF-8.
pub fn default_filename_charset_ignores_mb_internal_encoding(
    filename: &[u8],
    count_unit: &str,
    is_valid: bool,
) -> Result<(), Error> {
    let setup = Setup::new();
    setup.put_contents(b"1");

    let uploaded = uploaded_file(&setup.path, filename, None, None);
    let mut test = test_case();
    test.validate(
        &uploaded,
        &file(FileOptions {
            filename_count_unit: Some(count_unit.to_owned()),
            filename_charset_message: message(),
            ..FileOptions::default()
        }),
    )?;

    if is_valid {
        test.assert_no_violation();
    } else {
        let quoted = [b"\"", filename, b"\""].concat();
        test.build_violation("myMessage")
            .set_parameter("{{ name }}", Value::String(PhpString::from(quoted)))
            .set_parameter("{{ charset }}", "UTF-8")
            .set_code(File::FILENAME_INVALID_CHARACTERS)
            .assert_raised();
    }
    Ok(())
}
