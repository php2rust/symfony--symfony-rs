//! Upstream: symfony/notifier Tests/Transport/AbstractTransportFactoryTest.php

use symfony_notifier::transport::{AbstractTransportFactory, Dsn};

#[test]
fn testMissingPasswordDoesNotLeakCredentials() {
    // The anonymous factory's create() calls getPassword().
    let error = AbstractTransportFactory::get_password(
        &Dsn::new("foo://s3cr3t@default?token=s3cr3t").expect("dsn"),
    )
    .expect_err("IncompleteDsnException");

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\IncompleteDsnException"));
    assert_eq!(
        "Invalid \"foo://default\" notifier DSN: Password is not set.",
        error.message()
    );
    assert!(!error.message().contains("s3cr3t"));
}
