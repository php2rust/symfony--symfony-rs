//! Port of Symfony\Component\Translation\Tests\Provider\AbstractProviderFactoryTest.php.
//!
//! Upstream: symfony/translation Tests/Provider/AbstractProviderFactoryTest.php

use php2rs_rustfony_translation::provider::{AbstractProviderFactory, Dsn};

struct Factory;

impl AbstractProviderFactory for Factory {
    fn get_supported_schemes(&self) -> Vec<&str> {
        vec!["foo"]
    }
}

#[test]
fn testMissingPasswordDoesNotLeakCredentials() {
    let dsn = Dsn::new("foo://s3cr3t@default?token=s3cr3t").unwrap();

    let error = Factory.get_password(&dsn).unwrap_err();

    assert_eq!(
        "Invalid \"foo://default\" provider DSN: Password is not set.",
        String::from_utf8_lossy(error.get_message())
    );
}
