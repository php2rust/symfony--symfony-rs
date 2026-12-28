//! Upstream: symfony/unifonic-notifier Tests/UnifonicTransportFactoryTest.php

use php2rs_rustfony_unifonic_notifier::UnifonicTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> UnifonicTransportFactory {
    UnifonicTransportFactory::default()
}

#[rstest]
#[case::d0(
    "unifonic://host.test?from=Sender",
    "unifonic://s3cr3t@host.test?from=Sender"
)]
#[case::d1("unifonic://host.test", "unifonic://s3cr3t@host.test")]
fn testCreate(factory: UnifonicTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "unifonic://host.test?from=Sender")]
#[case::d1(true, "unifonic://default?from=Sender")]
#[case::d2(false, "somethingElse://host.test?from=Sender")]
fn testSupports(factory: UnifonicTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://host.test?from=Sender", None)]
#[case::d1("somethingElse://s3cr3t@host.test?from=Sender", None)]
fn testUnsupportedSchemeException(
    factory: UnifonicTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0(
    "unifonic://host.test",
    Some("Invalid \"unifonic://host.test\" notifier DSN: User is not set.")
)]
fn testIncompleteDsnException(
    factory: UnifonicTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
