//! Port of UrlTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/UrlTest.php

use php2rs_rustfony_validator::constraints::url::{Url, UrlOptions};
use php2rs_rustfony_validator::constraints::{Names, Normalizer};

#[test]
fn testNormalizerCanBeSet() {
    let url = Url::new(UrlOptions {
        normalizer: Some(Normalizer::trim()),
        require_tld: Some(true),
        ..UrlOptions::default()
    });
    assert_eq!(
        url.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
}

#[test]
fn testProtocolsAsString() {
    for protocol in ["*", "http"] {
        let constraint = Url::new(UrlOptions {
            protocols: Some(Names::from(protocol)),
            require_tld: Some(true),
            ..UrlOptions::default()
        });
        assert_eq!(constraint.protocols, [protocol]);
    }
}

#[test]
fn testAttributes() {
    use crate::common::{
        attached_data, default_groups, load_attributes, my_group, property_constraint,
    };

    let metadata = load_attributes("UrlDummy");

    let a: Url = property_constraint(&metadata, "a");
    assert_eq!(a.protocols, ["http", "https"]);
    assert!(!a.relative_protocol);
    assert_eq!(a.normalizer, None);
    assert!(!a.require_tld);

    let b: Url = property_constraint(&metadata, "b");
    assert_eq!(b.protocols, ["ftp", "gopher"]);
    assert_eq!(
        b.normalizer.as_ref().and_then(Normalizer::name),
        Some("trim")
    );
    assert_eq!(b.message, "myMessage");
    assert_eq!(b.base.groups(), default_groups("UrlDummy"));
    assert!(!b.require_tld);

    let c: Url = property_constraint(&metadata, "c");
    assert!(c.relative_protocol);
    assert_eq!(c.base.groups(), my_group());
    assert_eq!(c.base.payload, attached_data());
    assert!(!c.require_tld);

    let d: Url = property_constraint(&metadata, "d");
    assert_eq!(d.protocols, ["http", "https"]);
    assert!(!d.relative_protocol);
    assert_eq!(d.normalizer, None);
    assert!(d.require_tld);
}
