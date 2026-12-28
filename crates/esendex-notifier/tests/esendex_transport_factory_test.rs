//! Upstream: symfony/esendex-notifier Tests/EsendexTransportFactoryTest.php

use php2rs_rustfony_esendex_notifier::EsendexTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> EsendexTransportFactory {
    EsendexTransportFactory::default()
}

#[rstest]
#[case::d0(
    "esendex://host.test?accountreference=ACCOUNTREFERENCE&from=FROM",
    "esendex://email:password@host.test?accountreference=ACCOUNTREFERENCE&from=FROM"
)]
fn testCreate(factory: EsendexTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    true,
    "esendex://email:password@host?accountreference=ACCOUNTREFERENCE&from=FROM"
)]
#[case::d1(false, "somethingElse://email:password@default")]
fn testSupports(factory: EsendexTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "somethingElse://email:password@default?accountreference=ACCOUNTREFERENCE&from=FROM",
    None
)]
#[case::d1(
    "somethingElse://email:password@host?accountreference=ACCOUNTREFERENCE",
    None
)]
fn testUnsupportedSchemeException(
    factory: EsendexTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_credentials("esendex://host?accountreference=ACCOUNTREFERENCE&from=FROM", None)]
#[case::missing_email(
    "esendex://:password@host?accountreference=ACCOUNTREFERENCE&from=FROM",
    None
)]
#[case::missing_password(
    "esendex://email:@host?accountreference=ACCOUNTREFERENCE&from=FROM",
    None
)]
fn testIncompleteDsnException(
    factory: EsendexTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from(
    "esendex://email:password@host?accountreference=ACCOUNTREFERENCE",
    None
)]
#[case::missing_option_accountreference("esendex://email:password@host?from=FROM", None)]
fn testMissingRequiredOptionException(
    factory: EsendexTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
