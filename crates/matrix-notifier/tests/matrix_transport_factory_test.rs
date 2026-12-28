//! Upstream: symfony/matrix-notifier Tests/MatrixTransportFactoryTest.php

use php2rs_rustfony_matrix_notifier::MatrixTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> MatrixTransportFactory {
    MatrixTransportFactory::default()
}

#[rstest]
#[case::d0("matrix://host.test", "matrix://host.test/?accessToken=1234")]
#[case::d1("matrix://host.test:8008", "matrix://host.test:8008/?accessToken=1234")]
#[case::d2(
    "matrix://host.test:8008",
    "matrix://host.test:8008/?accessToken=1234&ssl=true"
)]
fn testCreate(factory: MatrixTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "matrix://host.test/?accessToken=1234")]
#[case::d1(true, "matrix://host.test:8008/?accessToken=1234")]
#[case::d2(true, "matrix://host.test:8008/?accessToken=1234&ssl=true")]
#[case::d3(false, "somethingElse://apiKey@default?from=TEST")]
fn testSupports(factory: MatrixTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default?from=FROM", None)]
fn testUnsupportedSchemeException(
    factory: MatrixTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_api_key("matrix://host.test", None)]
#[case::invalid_api_key("matrix://host.test/?ssl=true", None)]
fn testIncompleteDsnException(
    factory: MatrixTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
