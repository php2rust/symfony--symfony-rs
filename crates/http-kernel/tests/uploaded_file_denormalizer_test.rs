//! Port of Symfony\Component\HttpKernel\Tests\Controller\ArgumentResolver\UploadedFileDenormalizerTest.php.
//! The denormalizer is in symfony-serializer (feature `http-kernel`).
//!
//! Upstream: symfony/http-kernel Tests/Controller/ArgumentResolver/UploadedFileDenormalizerTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::uploaded_file_reference::UploadedFileReference;
use rstest::{fixture, rstest};
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_serializer::exception::Class;
use symfony_serializer::http_kernel::UploadedFileDenormalizer;
use symfony_serializer::normalizer::DenormalizerInterface;

use crate::payload_fixtures::{FILE, UPLOADED_FILE};

/// `new UploadedFile(__FILE__, 'file-small.txt')`: any file that exists.
#[fixture]
fn file() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    Value::new_object(UploadedFile::new(path, "file-small.txt", None, None, false).unwrap())
}

fn reference(file: &Value) -> Value {
    Value::new_object(UploadedFileReference::new(file.clone()))
}

fn supports(data: &Value, ty: &str) -> bool {
    UploadedFileDenormalizer
        .supports_denormalization(data, ty, None, &PhpArray::new())
        .unwrap()
}

#[rstest]
#[case::uploaded_file(UPLOADED_FILE)]
#[case::file(FILE)]
#[case::spl_file_info("SplFileInfo")]
fn testDenormalizeForTypesOfFiles(file: Value, #[case] ty: &str) {
    assert!(supports(&reference(&file), ty));
    let denormalized = UploadedFileDenormalizer
        .denormalize(reference(&file), ty, None, &PhpArray::new())
        .unwrap();
    assert!(file.identical(&denormalized));
}

#[rstest]
#[case::stringable("Stringable")]
#[case::std_class("stdClass")]
#[case::string("string")]
fn testDoesNotSupportOtherTypes(file: Value, #[case] ty: &str) {
    assert!(!supports(&reference(&file), ty));
}

#[rstest]
fn testDenormalizeFailsForOtherTypesOfFiles(file: Value) {
    assert!(supports(&reference(&file), "SplFileObject"));

    let e = UploadedFileDenormalizer
        .denormalize(
            reference(&file),
            "SplFileObject",
            None,
            &php_array! { "deserialization_path" => "image" },
        )
        .unwrap_err();
    let Class::NotNormalizableValue(e) = e.class else {
        panic!("not a NotNormalizableValueException")
    };
    assert_eq!(Some(vec!["SplFileObject".to_owned()]), e.expected_types);
    assert_eq!(Some("image"), e.path.as_deref());
}

#[rstest]
fn testDoesNotSupportOtherData(file: Value) {
    assert!(!supports(&file, UPLOADED_FILE));
    assert!(!supports(&Value::string("file-small.txt"), UPLOADED_FILE));
}
