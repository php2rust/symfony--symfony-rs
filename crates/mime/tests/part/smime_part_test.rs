//! SMimePartTest.php at symfony/mime v8.2.3: its `unserialize()` tests,
//! through `php2rs_rustfony_mime::serialization`. The `...ToStringGadget` class
//! does not exist in Rust, so a gadget `body` reads as an object of an
//! unknown class: PHP refuses such a body with a `TypeError` (it is not
//! `Stringable`), and no `__toString()` can run.
//!
//! Upstream: symfony/mime Tests/Part/SMimePartTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mime::Class;
use php2rs_rustfony_mime::part::SMimePart;
use php2rs_rustfony_mime::serialization::{
    serialize_part_data, serialize_payload, unserialize_part,
};

use crate::common::{gadget, std_class};

/// `(new SMimePart('body content', 'application', 'pkcs7-mime', []))->__serialize()`.
fn template() -> PhpArray {
    let part = SMimePart::new(
        "body content",
        "application",
        "pkcs7-mime",
        Vec::<(&str, Option<&str>)>::new(),
    );
    serialize_part_data(&mut part.into()).unwrap()
}

fn refused(template: &PhpArray) -> Class {
    unserialize_part(&serialize_payload(SMimePart::CLASS, template))
        .unwrap_err()
        .class()
}

#[test]
fn testUnserializeRejectsObjectInTypedStringProperty() {
    // provideTrampolineKeys()
    for (key, class) in [
        ("body", Class::Type),
        ("type", Class::BadMethodCall),
        ("subtype", Class::BadMethodCall),
    ] {
        let mut template = template();
        template.insert(key, gadget("SMimePartTestToStringGadget"));
        assert_eq!(class, refused(&template), "{key}");
    }
}

#[test]
fn testUnserializeRejectsNonStringValue() {
    // provideNonStringValues()
    for key in ["type", "subtype"] {
        for (name, value) in [
            ("int", Value::Int(123)),
            ("object", std_class()),
            ("null", Value::Null),
        ] {
            let mut template = template();
            template.insert(key, value);
            assert_eq!(Class::BadMethodCall, refused(&template), "{key} {name}");
        }
    }
}
