//! Upstream: symfony/firebase-notifier Tests/FirebaseTransportFactoryTest.php

use rstest::{fixture, rstest};
use symfony_firebase_notifier::FirebaseTransportFactory;
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> FirebaseTransportFactory {
    FirebaseTransportFactory::default()
}

#[rstest]
#[case::d0("firebase://host.test", "firebase://username:password@host.test")]
fn testCreate(factory: FirebaseTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "firebase://username:password@default")]
#[case::d1(false, "somethingElse://username:password@default")]
fn testSupports(factory: FirebaseTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://username:password@default", None)]
fn testUnsupportedSchemeException(
    factory: FirebaseTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("firebase://:password@default", None)]
#[case::d1("firebase://username@default", None)]
fn testIncompleteDsnException(
    factory: FirebaseTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
