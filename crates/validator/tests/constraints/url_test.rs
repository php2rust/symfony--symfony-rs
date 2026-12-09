//! Port of UrlTest.php. testAttributes waits for the `AttributeLoader`.
//!
//! Upstream: symfony/validator Tests/Constraints/UrlTest.php

use symfony_validator::constraints::url::{Url, UrlOptions};
use symfony_validator::constraints::{Names, Normalizer};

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
