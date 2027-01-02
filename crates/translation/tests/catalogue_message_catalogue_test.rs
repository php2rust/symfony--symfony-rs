//! Port of the separate Catalogue/MessageCatalogueTest.php regression.
//! Symfony tests copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Tests/Catalogue/MessageCatalogueTest.php
use common::{catalogue, messages};
use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;

use crate::common;
#[test]
fn testIcuMetadataKept() {
    let mc = catalogue(&[("messages", messages(&[("a", "new_a")]))]);
    let metadata = Value::Array(messages(&[("metadata", "value")]));
    mc.set_metadata(b"a", metadata.clone(), b"messages+intl-icu");
    assert_eq!(metadata, mc.get_metadata(b"a", b"messages"));
    assert_eq!(metadata, mc.get_metadata(b"a", b"messages+intl-icu"));
}

#[test]
fn testDomainMetadataIncludesRegularAndIcuMessages() {
    let catalogue = catalogue(&[]);
    catalogue.set_metadata(b"greeting", Value::from("hello"), b"messages");
    catalogue.set_metadata(b"count", Value::from("regular"), b"messages");
    catalogue.set_metadata(b"count", Value::from("icu"), b"messages+intl-icu");

    assert!(phpunit_equals(
        &Value::Array(messages(&[("greeting", "hello"), ("count", "icu")])),
        &catalogue.get_metadata(b"", b"messages")
    ));
    assert_eq!(
        Value::Array(messages(&[("count", "icu")])),
        catalogue.get_metadata(b"", b"messages+intl-icu")
    );
}
