//! Upstream: symfony/notifier Tests/Transport/AbstractTransportFactoryTest.php

use php2rs_rustfony_notifier::transport::{AbstractTransportFactory, Dsn};
use rstest::rstest;

#[rstest]
#[case::option_not_set("dummy://host.test", None)]
#[case::true_("dummy://host.test?ssl=true", Some(true))]
#[case::on("dummy://host.test?ssl=on", Some(true))]
#[case::one("dummy://host.test?ssl=1", Some(true))]
#[case::false_("dummy://host.test?ssl=false", Some(false))]
#[case::off("dummy://host.test?ssl=off", Some(false))]
#[case::zero("dummy://host.test?ssl=0", Some(false))]
#[case::empty("dummy://host.test?ssl=", Some(false))]
fn testGetSsl(#[case] dsn: &str, #[case] expected: Option<bool>) {
    let dsn = Dsn::new(dsn).expect("dsn");

    assert_eq!(expected, AbstractTransportFactory::get_ssl(&dsn));
}

#[test]
fn testMissingPasswordDoesNotLeakCredentials() {
    let error = AbstractTransportFactory::get_password(
        &Dsn::new("dummy://s3cr3t@default?token=s3cr3t").expect("dsn"),
    )
    .expect_err("IncompleteDsnException");

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\IncompleteDsnException"));
    assert_eq!(
        "Invalid \"dummy://default\" notifier DSN: Password is not set.",
        error.message()
    );
    assert!(!error.message().contains("s3cr3t"));
}
