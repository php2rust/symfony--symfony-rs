//! Upstream: symfony/sms-biuras-notifier Tests/SmsBiurasTransportFactoryTest.php

use php2rs_rustfony_sms_biuras_notifier::SmsBiurasTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SmsBiurasTransportFactory {
    SmsBiurasTransportFactory::default()
}

#[rstest]
#[case::d0(
    "smsbiuras://host.test?from=0611223344",
    "smsbiuras://uid:api_key@host.test?from=0611223344&test_mode=0"
)]
#[case::d1(
    "smsbiuras://host.test?from=0611223344&test_mode=1",
    "smsbiuras://uid:api_key@host.test?from=0611223344&test_mode=1"
)]
fn testCreate(factory: SmsBiurasTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "smsbiuras://uid:api_key@default?from=0611223344")]
#[case::d1(false, "somethingElse://uid:api_key@default?from=0611223344")]
fn testSupports(factory: SmsBiurasTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://uid:api_key@default?from=0611223344", None)]
#[case::d1("somethingElse://uid:api_key@default", None)]
fn testUnsupportedSchemeException(
    factory: SmsBiurasTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("smsbiuras://uid:@default?from=0611223344", None)]
#[case::d1("smsbiuras://uid@default?from=0611223344", None)]
fn testIncompleteDsnException(
    factory: SmsBiurasTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("smsbiuras://uid:api_key@default", None)]
fn testMissingRequiredOptionException(
    factory: SmsBiurasTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
