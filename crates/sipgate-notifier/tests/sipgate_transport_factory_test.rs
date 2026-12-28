//! Upstream: symfony/sipgate-notifier Tests/SipgateTransportFactoryTest.php

use php2rs_rustfony_sipgate_notifier::SipgateTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SipgateTransportFactory {
    SipgateTransportFactory::default()
}

#[rstest]
#[case::d0(
    "sipgate://host.test?senderId=s1",
    "sipgate://tokenId:token@host.test?senderId=s1"
)]
fn testCreate(factory: SipgateTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "sipgate://tokenId:token@host.test?senderId=s1")]
#[case::d1(false, "somethingElse://tokenId:token@host.test?senderId=s1")]
fn testSupports(factory: SipgateTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://tokenId:token@host.test?senderId=s1", None)]
#[case::d1("somethingElse://tokenId:token@host.test", None)]
fn testUnsupportedSchemeException(
    factory: SipgateTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("sipgate://:token@host.test?senderId=s1", None)]
#[case::d1("sipgate://tokenId@host.test?senderId=s1", None)]
fn testIncompleteDsnException(
    factory: SipgateTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
