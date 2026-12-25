//! NullProviderFactoryTest.php at symfony/translation v8.1.15. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Provider/NullProviderFactoryTest.php

use rstest::rstest;
use symfony_translation::Class;
use symfony_translation::provider::{
    Dsn, NullProvider, NullProviderFactory, ProviderFactoryInterface,
};

#[rstest]
fn testCreateThrowsUnsupportedSchemeException() {
    let error = NullProviderFactory
        .create(&Dsn::new("foo://localhost").unwrap())
        .unwrap_err();
    assert_eq!(error.class(), &Class::UnsupportedScheme);
}

#[rstest]
fn testCreate() {
    let provider = NullProviderFactory
        .create(&Dsn::new("null://null").unwrap())
        .unwrap();
    assert_eq!(provider.class(), NullProvider::CLASS);
}
