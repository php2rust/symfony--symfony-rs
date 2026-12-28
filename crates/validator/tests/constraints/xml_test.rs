//! Port of XmlTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/XmlTest.php

use php2rs_rustfony_validator::constraints::xml::{
    LIBXML_DTDLOAD, LIBXML_NOENT, LIBXML_NONET, Xml, XmlOptions,
};
use php2rs_rustfony_validator::exception::{Class, Error};

use crate::common::{
    attached_data, default_groups, load_attributes, my_group, property_constraint,
};

/// libxml's `LIBXML_NOERROR`.
const LIBXML_NOERROR: i64 = 32;

fn assert_error(result: Result<Xml, Error>, class: &Class, message: &str) {
    let error = result.err();
    assert!(
        matches!(&error, Some(e) if &e.class == class && e.message.contains(message)),
        "{error:?}"
    );
}

#[test]
fn testAttributes() {
    let metadata = load_attributes("XmlDummy");

    let b: Xml = property_constraint(&metadata, "b");
    assert_eq!(b.format_message, "myMessage");
    assert_eq!(b.schema_message, "mySchemaMessage");
    assert_eq!(b.schema_flags, LIBXML_NONET);
    assert_eq!(b.base.groups(), default_groups("XmlDummy"));
    assert_eq!(b.max_size, 5 * 1024 * 1024);

    let c: Xml = property_constraint(&metadata, "c");
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
}

#[test]
fn testInvalidSchemaPath() {
    let non_existent_file = "/path/to/non-existent-file.xsd";

    assert_error(
        Xml::new(XmlOptions {
            schema_path: Some(non_existent_file.to_owned()),
            ..XmlOptions::default()
        }),
        &Class::InvalidArgument,
        &format!("The XSD schema file \"{non_existent_file}\" does not exist or is unreadable."),
    );
}

#[test]
fn testSchemaFlagsRejectsNoEnt() {
    assert_error(
        Xml::new(XmlOptions {
            schema_flags: Some(LIBXML_NOENT),
            ..XmlOptions::default()
        }),
        &Class::ConstraintDefinition,
        "LIBXML_NOENT",
    );
}

#[test]
fn testSchemaFlagsRejectsDtdLoad() {
    assert_error(
        Xml::new(XmlOptions {
            schema_flags: Some(LIBXML_DTDLOAD),
            ..XmlOptions::default()
        }),
        &Class::ConstraintDefinition,
        "LIBXML_DTDLOAD",
    );
}

#[test]
fn testConstructorAlwaysSetsLibxmlNoNet() -> Result<(), Error> {
    let with_flags = |schema_flags| {
        Xml::new(XmlOptions {
            schema_flags,
            ..XmlOptions::default()
        })
    };
    assert_eq!(with_flags(None)?.schema_flags & LIBXML_NONET, LIBXML_NONET);
    assert_eq!(
        with_flags(Some(0))?.schema_flags & LIBXML_NONET,
        LIBXML_NONET
    );
    assert_eq!(
        with_flags(Some(LIBXML_NOERROR))?.schema_flags & LIBXML_NONET,
        LIBXML_NONET
    );
    Ok(())
}
