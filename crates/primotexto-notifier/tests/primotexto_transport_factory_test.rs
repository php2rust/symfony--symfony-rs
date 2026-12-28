//! Upstream: symfony/primotexto-notifier Tests/PrimotextoTransportFactoryTest.php

use php2rs_rustfony_primotexto_notifier::PrimotextoTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> PrimotextoTransportFactory {
    PrimotextoTransportFactory::default()
}

#[rstest]
#[case::d0("primotexto://host.test", "primotexto://apiKey@host.test")]
#[case::d1(
    "primotexto://host.test?from=TEST",
    "primotexto://apiKey@host.test?from=TEST"
)]
fn testCreate(factory: PrimotextoTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "primotexto://apiKey@default")]
#[case::d1(false, "somethingElse://apiKey@default")]
fn testSupports(factory: PrimotextoTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default", None)]
fn testUnsupportedSchemeException(
    factory: PrimotextoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::d0("primotexto://default", None)]
fn testIncompleteDsnException(
    factory: PrimotextoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
