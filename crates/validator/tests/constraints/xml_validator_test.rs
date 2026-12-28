//! Port of XmlValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/XmlValidatorTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StringableObject;
use php2rs_compatibility_tools::value::{PhpString, Value};
use php2rs_rustfony_validator::constraints::xml::{LIBXML_NONET, Xml, XmlOptions, XmlValidator};
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(XmlValidator))
}

/// `__DIR__.'/Fixtures/'.$name`, or `None` (with a note) when
/// `upstream/` is not fetched.
fn fixture(name: &str) -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/validator/Tests/Constraints/Fixtures");
    if !dir.is_dir() {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        return None;
    }
    Some(dir.join(name))
}

fn path_string(path: &std::path::Path) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::path::from_path(path)).into_owned()
}

fn file_contents(name: &str) -> Option<Value> {
    let path = fixture(name)?;
    std::fs::read(path)
        .ok()
        .map(|bytes| Value::String(bytes.into()))
}

fn with_schema(name: &str, schema_flags: Option<i64>) -> Option<Result<Xml, Error>> {
    let path = fixture(name)?;
    Some(Xml::new(XmlOptions {
        schema_path: Some(path_string(&path)),
        schema_flags,
        ..XmlOptions::default()
    }))
}

#[test]
fn testValidXmlFormatValue() -> Result<(), Error> {
    let bytes = |text: &[u8]| Value::String(PhpString::from(text.to_vec()));
    let mut values = vec![
        Value::from("<?xml version=\"1.0\" encoding=\"utf-8\" ?><code></code>"),
        Value::from("<code></code>"),
        Value::from("<test/>"),
        Value::from("<!DOCTYPE test SYSTEM \"test.dtd\"><test/>"),
        bytes(b"\xEF\xBB\xBF<?xml version=\"1.0\" encoding=\"UTF-8\"?><test/>"),
        bytes(b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><test>\xE9</test>"),
        bytes(b"<?xml version=\"1.0\" encoding=\"ISO-2022-JP\"?><test>\x1B$B\x46\x7C\x4B\x5C\x1B(B</test>"),
        bytes(&utf16le(
            "<?xml version=\"1.0\" encoding=\"UTF-16\"?><!DOCTYPE test SYSTEM \"test.dtd\"><test/>",
        )),
        Value::new_object(StringableObject::new(
            "Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\StringableValue",
            "<test>test</test>",
        )),
    ];
    if let Some(example) = file_contents("example.xml") {
        values.insert(3, example);
    }
    for value in values {
        let mut test = test_case();
        test.validate(&value, &Xml::new(XmlOptions::default())?)?;
        test.assert_no_violation();
    }
    Ok(())
}

const INVALID_XML_FORMAT_VALUES: [&str; 8] = [
    "test",
    "<?xml version=\"1\" ?><code></code>",
    "<?xml version=\"1.0\" encoding=\"\" ?>",
    "<test><test>",
    "<test><test/",
    "<test>",
    "</test>",
    "<test><test/>",
];

fn assert_invalid_format(value: &[u8]) -> Result<(), Error> {
    let mut test = test_case();
    let constraint = Xml::new(XmlOptions {
        format_message: Some("myMessage".to_owned()),
        ..XmlOptions::default()
    })?;
    test.validate(&Value::String(PhpString::from(value.to_vec())), &constraint)?;
    let quoted = [b"\"", value, b"\""].concat();
    test.build_violation("myMessage")
        .set_parameter("{{ value }}", Value::String(PhpString::from(quoted)))
        .set_code(Xml::INVALID_XML_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testInvalidXmlFormatValue() -> Result<(), Error> {
    for value in INVALID_XML_FORMAT_VALUES {
        assert_invalid_format(value.as_bytes())?;
    }
    Ok(())
}

/// `mb_convert_encoding($text, 'UTF-16LE', 'UTF-8')`.
fn utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// `mb_convert_encoding($text, 'UTF-32BE', 'UTF-8')`.
fn utf32be(text: &str) -> Vec<u8> {
    text.chars()
        .flat_map(|c| u32::from(c).to_be_bytes())
        .collect()
}

/// `getValuesWithMarkupDeclarations()`.
fn values_with_markup_declarations() -> Vec<Vec<u8>> {
    let entity = "?><!DOCTYPE test [<!ENTITY x \"x\">]><test>&x;</test>";
    vec![
        b"<!DOCTYPE test [<!ENTITY x \"x\">]><test>&x;</test>".to_vec(),
        b"<!DOCTYPE test [<!ATTLIST test a CDATA \"b\">]><test/>".to_vec(),
        utf16le(&format!("<?xml version=\"1.0\" encoding=\"UTF-16\"{entity}")),
        [
            b"<?xml version=\"1.0\" encoding=\"UTF-16LE\"".to_vec(),
            utf16le(entity),
        ]
        .concat(),
        utf32be(&format!("<?xml version=\"1.0\"{entity}")),
        b"<?xml version=\"1.0\" encoding=\"ISO-2022-JP\"?><!DOCTYPE test [<!ATT\x1B(BLIST test a CDATA \"b\">]><test/>".to_vec(),
        b"\xEF\xBB\xBF<?xml version=\"1.0\" encoding=\"ISO-2022-JP\"?><!DOCTYPE test [<!ENT\x1B(BITY x \"x\">]><test>&x;</test>".to_vec(),
        b"<?xml version=\"1.0\" encoding=\"ISO-2022-KR\"?>\x1B$)C<!DOCTYPE test [<!ENT\x0FITY x \"x\">]><test>&x;</test>".to_vec(),
        b"<?xml version=\"1.0\" encoding=\"UTF-7\"?>+ADwAIQ-DOCTYPE test +AFsAPAAh-ENTITY x +ACI-x+ACIAPgBdAD4APA-test+AD4AJg-x+ADsAPA-/test+AD4-".to_vec(),
        b"<?xml version=\"1.0\" encoding=\"IBM037\"\x6F\x6E\x4C\x5A\xC4\xD6\xC3\xE3\xE8\xD7\xC5\x40\x81\x40\xBA\x4C\x5A\xC5\xD5\xE3\xC9\xE3\xE8\x40\xA7\x40\x7F\xA7\x7F\x6E\xBB\x6E\x4C\x81\x6E\x50\xA7\x5E\x4C\x61\x81\x6E".to_vec(),
        b"\x4C\x6F\xA7\x94\x93\x40\xA5\x85\x99\xA2\x89\x96\x95\x7E\x7F\xF1\x4B\xF0\x7F\x6F\x6E\x4C\x81\x61\x6E".to_vec(),
        [
            b"\xFF\xFE".to_vec(),
            utf16le("<?xml version=\"1.0\" encoding=\"UTF-16BE\"?><test/>"),
        ]
        .concat(),
    ]
}

/// The port follows the oracle's libxml 2.9.14.
#[test]
fn testMarkupDeclarationsAreInvalidBeforeLibxml212() -> Result<(), Error> {
    for value in values_with_markup_declarations() {
        assert_invalid_format(&value)?;
    }
    Ok(())
}

#[test]
fn testAmplifyingValuesAreInvalid() -> Result<(), Error> {
    // parameter entity
    assert_invalid_format(
        format!(
            "<!DOCTYPE r [<!ENTITY % a \"{}\">{}]><r/>",
            "<!--c-->".repeat(800),
            "%a;".repeat(2000)
        )
        .as_bytes(),
    )?;
    // attribute defaults
    let attributes = (1..=500)
        .map(|i| format!("<!ATTLIST e a{i} CDATA \"v\">"))
        .collect::<Vec<_>>()
        .concat();
    assert_invalid_format(
        format!("<!DOCTYPE r [{attributes}]><r>{}</r>", "<e/>".repeat(500)).as_bytes(),
    )
}

#[test]
fn testValidXmlSchema() -> Result<(), Error> {
    let (Some(xml), Some(constraint)) = (
        file_contents("example.xml"),
        with_schema("example.xsd", None),
    ) else {
        return Ok(());
    };

    let mut test = test_case();
    test.validate(&xml, &constraint?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidXmlSchema() -> Result<(), Error> {
    // Missing the required <author> element
    let xml =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<book>\n  <title>The Title</title>\n</book>";

    let Some(constraint) = with_schema("example.xsd", None) else {
        return Ok(());
    };

    let mut test = test_case();
    test.validate(&Value::from(xml), &constraint?)?;

    // Since the exact error message depends on libxml, we'll just check that a violation was raised
    // with the correct error code
    let violations = test.context.get_violations();
    assert_eq!(violations.count(), 1);
    assert_eq!(
        violations.iter().next().and_then(|v| v.get_code()),
        Some(Xml::INVALID_SCHEMA_ERROR)
    );
    Ok(())
}

#[test]
fn testXmlSchemaWithFlags() -> Result<(), Error> {
    let (Some(xml), Some(constraint)) = (
        file_contents("example.xml"),
        // Use LIBXML_NONET flag to disallow network access during validation
        with_schema("example.xsd", Some(LIBXML_NONET)),
    ) else {
        return Ok(());
    };

    let mut test = test_case();
    test.validate(&xml, &constraint?)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testInvalidSchemaThrowsException() -> Result<(), Error> {
    let (Some(xml), Some(constraint), Some(path)) = (
        file_contents("example.xml"),
        with_schema("invalid.xsd", None),
        fixture("invalid.xsd"),
    ) else {
        return Ok(());
    };
    let real_path = php2rs_compatibility_tools::value::path::realpath(
        &php2rs_compatibility_tools::value::path::from_path(&path),
    )
    .ok_or_else(|| Error::new(Class::Runtime, "realpath"))?;

    let mut test = test_case();
    let result = test.validate(&xml, &constraint?);

    let expected = format!(
        "The XSD schema file \"{}\" is not valid.",
        String::from_utf8_lossy(&real_path)
    );
    assert!(
        matches!(&result, Err(e) if e.class == Class::InvalidArgument && e.message == expected),
        "{result:?}"
    );
    Ok(())
}

#[test]
fn testTooLargePayloadRaisesViolation() -> Result<(), Error> {
    let constraint = Xml::new(XmlOptions {
        too_large_message: Some("myTooLargeMessage".to_owned()),
        max_size: Some(64),
        ..XmlOptions::default()
    })?;

    let value = format!("<root>{}</root>", "a".repeat(80));

    let mut test = test_case();
    test.validate(&Value::from(value.as_str()), &constraint)?;

    test.build_violation("myTooLargeMessage")
        .set_parameter("{{ size }}", value.len().to_string().as_str())
        .set_parameter("{{ limit }}", "64")
        .set_code(Xml::TOO_LARGE_ERROR)
        .assert_raised();
    Ok(())
}

#[test]
fn testPayloadAtLimitIsValidated() -> Result<(), Error> {
    let value = "<root/>";
    let constraint = Xml::new(XmlOptions {
        max_size: i64::try_from(value.len()).ok(),
        ..XmlOptions::default()
    })?;

    let mut test = test_case();
    test.validate(&Value::from(value), &constraint)?;
    test.assert_no_violation();
    Ok(())
}

#[test]
fn testNonPositiveMaxSizeIsRejected() {
    for max_size in [0, -1] {
        let result = Xml::new(XmlOptions {
            max_size: Some(max_size),
            ..XmlOptions::default()
        });
        assert!(
            matches!(&result, Err(e) if e.class == Class::ConstraintDefinition),
            "{result:?}"
        );
    }
}
