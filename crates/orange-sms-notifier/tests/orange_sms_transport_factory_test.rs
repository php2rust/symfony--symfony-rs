//! Upstream: symfony/orange-sms-notifier Tests/OrangeSmsTransportFactoryTest.php

use php2rs_rustfony_orange_sms_notifier::OrangeSmsTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> OrangeSmsTransportFactory {
    OrangeSmsTransportFactory::default()
}

#[rstest]
#[case::d0(
    "orange-sms://host.test?from=FROM&sender_name=SENDER_NAME",
    "orange-sms://CLIENT_ID:CLIENT_SECRET@host.test?from=FROM&sender_name=SENDER_NAME"
)]
fn testCreate(factory: OrangeSmsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    true,
    "orange-sms://CLIENT_ID:CLIENT_SECRET@default?from=FROM&sender_name=SENDER_NAME"
)]
#[case::d1(false, "somethingElse://CLIENT_ID:CLIENT_SECRET@default")]
fn testSupports(factory: OrangeSmsTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "somethingElse://CLIENT_ID:CLIENT_SECRET@default?from=FROM&sender_name=SENDER_NAME",
    None
)]
#[case::d1(
    "somethingElse://CLIENT_ID:CLIENT_SECRET@host?sender_name=SENDER_NAME",
    None
)]
fn testUnsupportedSchemeException(
    factory: OrangeSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_credentials("orange-sms://default?from=FROM&sender_name=SENDER_NAME", None)]
#[case::missing_client_id(
    "orange-sms://:CLIENT_SECRET@default?from=FROM&sender_name=SENDER_NAME",
    None
)]
#[case::missing_client_secret(
    "orange-sms://CLIENT_ID:@default?from=FROM&sender_name=SENDER_NAME",
    None
)]
fn testIncompleteDsnException(
    factory: OrangeSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from(
    "orange-sms://CLIENT_ID:CLIENT_SECRET@default?sender_name=SENDER_NAME",
    None
)]
fn testMissingRequiredOptionException(
    factory: OrangeSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
