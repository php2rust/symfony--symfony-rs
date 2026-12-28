//! Upstream: symfony/all-my-sms-notifier Tests/AllMySmsTransportFactoryTest.php

use php2rs_rustfony_all_my_sms_notifier::AllMySmsTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> AllMySmsTransportFactory {
    AllMySmsTransportFactory::default()
}

#[rstest]
#[case::d0("allmysms://host.test", "allmysms://login:apiKey@host.test")]
#[case::d1(
    "allmysms://host.test?from=TEST",
    "allmysms://login:apiKey@host.test?from=TEST"
)]
fn testCreate(factory: AllMySmsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "allmysms://login:apiKey@default")]
#[case::d1(false, "somethingElse://login:apiKey@default")]
fn testSupports(factory: AllMySmsTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://login:apiKey@default")]
fn testUnsupportedSchemeException(factory: AllMySmsTransportFactory, #[case] dsn: &str) {
    test_case::unsupported_scheme_exception(&factory, dsn, None);
}

#[rstest]
#[case::d0("allmysms://login@default")]
#[case::d1("allmysms://:apiKey@default")]
fn testIncompleteDsnException(factory: AllMySmsTransportFactory, #[case] dsn: &str) {
    test_case::incomplete_dsn_exception(&factory, dsn, None);
}
