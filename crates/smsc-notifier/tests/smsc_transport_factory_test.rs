//! Upstream: symfony/smsc-notifier Tests/SmscTransportFactoryTest.php

use php2rs_rustfony_smsc_notifier::SmscTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SmscTransportFactory {
    SmscTransportFactory::default()
}

#[rstest]
#[case::d0(
    "smsc://host.test?from=MyApp",
    "smsc://login:password@host.test?from=MyApp"
)]
#[case::d9(
    "smsc://host.test:8080?from=MyApp",
    "smsc://login:password@host.test:8080?from=MyApp"
)]
fn testCreate(factory: SmscTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "smsc://login:password@default?from=MyApp")]
#[case::d1(false, "somethingElse://login:password@default?from=MyApp")]
fn testSupports(factory: SmscTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://login:password@default?from=MyApp", None)]
#[case::d1("somethingElse://login:password@default", None)]
fn testUnsupportedSchemeException(
    factory: SmscTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("smsc://login:password@default", None)]
fn testMissingRequiredOptionException(
    factory: SmscTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
