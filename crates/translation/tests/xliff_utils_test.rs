//! XliffUtilsTest.php at symfony/translation v8.2.3. Names and assertions
//! are PHPUnit's; provider rows are upstream's, written as literals.
//! `getFileUrl()` is public here (upstream reaches it by reflection).
//!
//! Upstream: symfony/translation Tests/Util/XliffUtilsTest.php

use php2rs_compatibility_tools::dom::{LoadOptions, load_xml};
use php2rs_rustfony_translation::XliffUtils;
use rstest::rstest;

/// `providePaths()`
const PATHS: &[(&str, &str, &str)] = &[
    (
        "plain POSIX path",
        "/tmp/symfony123",
        "file:////tmp/symfony123",
    ),
    (
        "POSIX path with spaces",
        "/tmp/dir with space/symfony123",
        "file:////tmp/dir%20with%20space/symfony123",
    ),
    (
        "POSIX path with non-ASCII characters",
        "/tmp/中文/symfony123",
        "file:////tmp/%E4%B8%AD%E6%96%87/symfony123",
    ),
];

#[test]
fn testGetFileUrlEncodesPathSegments() {
    for (name, path, expected) in PATHS {
        assert_eq!(
            String::from_utf8_lossy(&XliffUtils::get_file_url(path.as_bytes())),
            *expected,
            "{name}"
        );
    }
}

#[test]
fn testValidateSchemaDoesNotResolveExternalEntities() {
    // php-dom loads nothing from a file or the network (no entity loader
    // to observe): the document validates with no error and no load.
    let loaded = load_xml(
        concat!(
            r#"<?xml version="1.0"?>"#,
            r#"<!DOCTYPE xliff [<!ENTITY xxe SYSTEM "http://127.0.0.1:1/payload.dtd">]>"#,
            r#"<xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2">"#,
            r#"<file source-language="en" datatype="plaintext" original="file.ext"><body/></file>"#,
            r#"</xliff>"#
        )
        .as_bytes(),
        LoadOptions::default(),
    )
    .expect("loads");
    let dom = loaded.document.expect("a document");

    let result = XliffUtils::validate_schema(&dom);
    assert!(
        matches!(result, Ok(Ok(ref errors)) if errors.is_empty()),
        "{result:?}"
    );
}

/// `createXliff($body, $header, $fileAttributes)`.
fn create_xliff(body: &str, header: &str, file_attributes: &str) -> String {
    let header = if header.is_empty() {
        String::new()
    } else {
        format!("<header>{header}</header>")
    };
    format!(
        r#"<?xml version="1.0"?><xliff version="1.2" xmlns="urn:oasis:names:tc:xliff:document:1.2"><file source-language="en" target-language="fr" original="file.ext" {file_attributes}>{header}<body>{body}</body></file></xliff>"#
    )
}

/// The messages of `XliffUtils::validateSchema($dom)`.
fn validate(xml: &str) -> Vec<String> {
    let dom = load_xml(xml.as_bytes(), LoadOptions::default())
        .expect("loads")
        .document
        .expect("a document");
    XliffUtils::validate_schema(&dom)
        .expect("validates")
        .expect("validates")
        .iter()
        .map(|error| error.message.clone())
        .collect()
}

#[rstest]
#[case::common_elements(
    r#"<trans-unit id="a" resname="foo"><source>foo</source><target state="translated">bar</target><note priority="1" from="dev">baz</note></trans-unit>"#,
    r#"<tool tool-id="symfony" tool-name="Symfony"/><note>qux</note><prop-group><prop prop-type="key">value</prop></prop-group>"#
)]
#[case::groups_and_inline_elements(
    r#"<group id="g"><trans-unit id="a" approved="yes"><source>foo <g id="1">bar</g></source><target state="x-reviewed">bar</target></trans-unit></group>"#,
    ""
)]
#[case::xml_attributes(
    r#"<trans-unit id="a" xml:space="preserve"><source xml:lang="en">foo</source><target xml:lang="fr">bar</target></trans-unit>"#,
    ""
)]
#[case::alternative_translations(
    r#"<trans-unit id="a"><source>foo</source><target>bar</target><alt-trans><target>baz</target></alt-trans></trans-unit>"#,
    ""
)]
fn testValidateSchemaAcceptsValidDocuments(#[case] body: &str, #[case] header: &str) {
    assert_eq!(
        Vec::<String>::new(),
        validate(&create_xliff(body, header, r#"datatype="plaintext""#))
    );
}

const PLAINTEXT: &str = r#"datatype="plaintext""#;
const UNIT: &str = r#"<trans-unit id="a"><source>foo</source><target>bar</target></trans-unit>"#;

#[rstest]
#[case::duplicate_unit_ids("K_unit_id", &[UNIT, UNIT].concat(), "", PLAINTEXT)]
#[case::duplicate_tool_ids(
    "K_tool-id",
    UNIT,
    r#"<tool tool-id="foo" tool-name="Foo"/><tool tool-id="foo" tool-name="Bar"/>"#,
    PLAINTEXT
)]
#[case::unknown_tool("KR_file_tool-id", UNIT, "", r#"datatype="plaintext" tool-id="foo""#)]
#[case::unknown_phase(
    "KR_phase-name",
    r#"<trans-unit id="a" phase-name="foo"><source>foo</source></trans-unit>"#,
    "",
    PLAINTEXT
)]
#[case::invalid_state(
    "AttrType_state",
    r#"<trans-unit id="a"><source>foo</source><target state="done">bar</target></trans-unit>"#,
    "",
    PLAINTEXT
)]
#[case::invalid_priority(
    "AttrType_priority",
    r#"<trans-unit id="a"><source>foo</source><note priority="11">bar</note></trans-unit>"#,
    "",
    PLAINTEXT
)]
#[case::invalid_datatype("AttrType_datatype", UNIT, "", r#"datatype="foo""#)]
#[case::xsi_type(
    "xsi:type",
    r#"<trans-unit id="a"><source xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xsd="http://www.w3.org/2001/XMLSchema" xsi:type="xsd:string">foo</source></trans-unit>"#,
    "",
    PLAINTEXT
)]
fn testValidateSchemaReportsInvalidDocuments(
    #[case] expected_error: &str,
    #[case] body: &str,
    #[case] header: &str,
    #[case] file_attributes: &str,
) {
    let errors = validate(&create_xliff(body, header, file_attributes));

    assert_eq!(1, errors.len(), "{errors:?}");
    assert!(errors[0].contains(expected_error), "{errors:?}");
}
