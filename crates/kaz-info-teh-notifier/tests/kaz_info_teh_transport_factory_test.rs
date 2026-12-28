//! Upstream: symfony/kaz-info-teh-notifier Tests/KazInfoTehTransportFactoryTest.php

use php2rs_rustfony_kaz_info_teh_notifier::KazInfoTehTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> KazInfoTehTransportFactory {
    KazInfoTehTransportFactory::default()
}

#[rstest]
#[case::d0(
    "kaz-info-teh://kazinfoteh.org:9507?sender=symfony",
    "kaz-info-teh://username:password@default?sender=symfony"
)]
#[case::d1(
    "kaz-info-teh://host.test?sender=Symfony",
    "kaz-info-teh://username:password@host.test?sender=Symfony"
)]
fn testCreate(factory: KazInfoTehTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "kaz-info-teh://username:password@default?sender=Symfony")]
#[case::d1(false, "somethingElse://username:password@default?sender=Symfony")]
fn testSupports(factory: KazInfoTehTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://username:password@default?sender=acme", None)]
#[case::d1("somethingElse://username:password@default", None)]
#[case::d2("somethingElse://default", None)]
fn testUnsupportedSchemeException(
    factory: KazInfoTehTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_username("kaz-info-teh://default?sender=0611223344", None)]
#[case::missing_password("kaz-info-teh://username@default?sender=0611223344", None)]
fn testIncompleteDsnException(
    factory: KazInfoTehTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_sender("kaz-info-teh://username:password@default", None)]
fn testMissingRequiredOptionException(
    factory: KazInfoTehTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
