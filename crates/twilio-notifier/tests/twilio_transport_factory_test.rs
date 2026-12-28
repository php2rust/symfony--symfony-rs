//! Upstream: symfony/twilio-notifier Tests/TwilioTransportFactoryTest.php

use php2rs_rustfony_twilio_notifier::TwilioTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> TwilioTransportFactory {
    TwilioTransportFactory::default()
}

#[rstest]
#[case::d0(
    "twilio://host.test?from=0611223344",
    "twilio://accountSid:authToken@host.test?from=0611223344"
)]
fn testCreate(factory: TwilioTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "twilio://accountSid:authToken@default?from=0611223344")]
#[case::d1(false, "somethingElse://accountSid:authToken@default?from=0611223344")]
fn testSupports(factory: TwilioTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://accountSid:authToken@default?from=0611223344", None)]
#[case::d1("somethingElse://accountSid:authToken@default", None)]
fn testUnsupportedSchemeException(
    factory: TwilioTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("twilio://:authToken@default?from=0611223344", None)]
#[case::d1("twilio://accountSid:@default?from=0611223344", None)]
fn testIncompleteDsnException(
    factory: TwilioTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("twilio://accountSid:authToken@default", None)]
fn testMissingRequiredOptionException(
    factory: TwilioTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
