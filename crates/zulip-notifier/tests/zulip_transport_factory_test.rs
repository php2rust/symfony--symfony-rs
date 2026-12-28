//! Upstream: symfony/zulip-notifier Tests/ZulipTransportFactoryTest.php

use php2rs_rustfony_zulip_notifier::ZulipTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> ZulipTransportFactory {
    ZulipTransportFactory::default()
}

#[rstest]
#[case::d0(
    "zulip://host.test?channel=testChannel",
    "zulip://email:token@host.test?channel=testChannel"
)]
fn testCreate(factory: ZulipTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "zulip://host?channel=testChannel")]
#[case::d1(false, "somethingElse://host?channel=testChannel")]
fn testSupports(factory: ZulipTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://email:token@host?channel=testChannel", None)]
#[case::d1("somethingElse://email:token@host", None)]
fn testUnsupportedSchemeException(
    factory: ZulipTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_email_or_token("zulip://testOneOfEmailOrToken@host.test?channel=testChannel", None)]
fn testIncompleteDsnException(
    factory: ZulipTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_channel("zulip://email:token@host", None)]
fn testMissingRequiredOptionException(
    factory: ZulipTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
