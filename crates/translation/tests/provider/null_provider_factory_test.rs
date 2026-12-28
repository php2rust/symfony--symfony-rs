//! NullProviderFactoryTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Provider/NullProviderFactoryTest.php

use php2rs_rustfony_translation::Class;
use php2rs_rustfony_translation::provider::{
    Dsn, NullProvider, NullProviderFactory, ProviderFactoryInterface,
};
use rstest::rstest;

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
