//! Port of Symfony\Component\Translation\Tests\Dumper\JsonFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/JsonFileDumperTest.php

use php2rs_compatibility_tools::value::json::JSON_HEX_QUOT;
use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_translation::dumper::{DumperInterface, JsonFileDumper};

use super::{assert_equals_fixture, catalogue_with, format};
use crate::common::TmpDir;

#[test]
fn testFormatCatalogue() {
    let catalogue = catalogue_with("en", &[("foo", "bar")]);

    let dumper = JsonFileDumper::new();

    assert_equals_fixture(
        "resources.json",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}

#[test]
fn testDumpWithCustomEncoding() {
    let catalogue = catalogue_with("en", &[("foo", "\"bar\"")]);

    let dumper = JsonFileDumper::new();

    assert_equals_fixture(
        "resources.dump.json",
        &format(
            &dumper,
            &catalogue,
            "messages",
            &php_array!["json_encoding" => JSON_HEX_QUOT],
        ),
    );
}

#[test]
fn testEncodingFailurePreservesExistingCatalogue() {
    let dir = TmpDir::new("sf_json_file_dumper");
    std::fs::create_dir_all(&dir.0).unwrap();
    let path = dir.0.join("catalogue");
    std::fs::write(&path, r#"{"title":"Original"}"#).unwrap();
    let mut dumper = JsonFileDumper::new();
    dumper.set_relative_path_template("catalogue");
    let catalogue = catalogue_with("en", &[]);
    catalogue.set(b"title", b"\xFF", b"messages");

    let error = dumper
        .dump(
            &catalogue,
            &php_array!["path" => dir.0.to_string_lossy().into_owned()],
        )
        .expect_err("Invalid UTF-8 should fail the dump.");

    assert_eq!("JsonException", error.class().name());
    assert_eq!(
        r#"{"title":"Original"}"#,
        std::fs::read_to_string(&path).unwrap()
    );
}
