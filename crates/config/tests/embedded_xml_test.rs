//! `XmlUtils` reads an XML file and a schema that are inside the program
//! (`vendor://`).
//!
//! Upstream: none

use std::path::Path;

use php2rs_rustfony_config::util::{Validation, XmlUtils};
use rstest::rstest;
use symfony_finder::embedded::embed;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/Util");

/// Embeds a fixture of `XmlUtilsTest` and returns its URL.
fn embedded(name: &str) -> String {
    let contents = std::fs::read(Path::new(FIXTURES).join(name)).unwrap_or_default();
    embed(&format!("acme/xml/{name}"), &contents)
}

/// The message of the error of `loadFile($file, $schema)`, or `""`.
fn message(file: &str, schema: &str) -> String {
    let result = XmlUtils::load_file(Path::new(file), Some(Validation::Schema(Path::new(schema))));
    result.err().map_or_else(String::new, |e| {
        String::from_utf8_lossy(e.get_message()).into_owned()
    })
}

#[rstest]
#[case::valid("valid.xml", false)]
#[case::refused_by_the_schema("invalid_schema.xml", true)]
fn embedded_files_give_the_result_of_the_files_on_disk(#[case] name: &str, #[case] refused: bool) {
    let on_disk = |name: &str| format!("{FIXTURES}/{name}");
    let expected = message(&on_disk(name), &on_disk("schema.xsd"));
    assert_eq!(refused, !expected.is_empty());

    assert_eq!(expected, message(&embedded(name), &embedded("schema.xsd")));
}

#[test]
fn a_missing_embedded_file_is_not_a_file() {
    assert_eq!(
        "Resource \"vendor://acme/xml/missing.xml\" is not a file.",
        message(
            "vendor://acme/xml/missing.xml",
            "vendor://acme/xml/schema.xsd"
        )
    );
}
