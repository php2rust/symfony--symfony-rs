//! Port of XmlValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/XmlValidatorTest.php

use std::path::PathBuf;
use std::sync::Arc;

use php_value::Value;
use php_value::object::StringableObject;
use symfony_validator::constraints::xml::{LIBXML_NONET, Xml, XmlOptions, XmlValidator};
use symfony_validator::exception::{Class, Error};
use symfony_validator::test::ConstraintValidatorTestCase;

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
    String::from_utf8_lossy(&php_value::path::from_path(path)).into_owned()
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
    let mut values = vec![
        Value::from("<?xml version=\"1.0\" encoding=\"utf-8\" ?><code></code>"),
        Value::from("<code></code>"),
        Value::from("<test/>"),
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

#[test]
fn testInvalidXmlFormatValue() -> Result<(), Error> {
    for value in INVALID_XML_FORMAT_VALUES {
        let mut test = test_case();
        let constraint = Xml::new(XmlOptions {
            format_message: Some("myMessage".to_owned()),
            ..XmlOptions::default()
        })?;
        test.validate(&Value::from(value), &constraint)?;
        test.build_violation("myMessage")
            .set_parameter("{{ value }}", format!("\"{value}\"").as_str())
            .set_code(Xml::INVALID_XML_ERROR)
            .assert_raised();
    }
    Ok(())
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
    let real_path = php_value::path::realpath(&php_value::path::from_path(&path))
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
