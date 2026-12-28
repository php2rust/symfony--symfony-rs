//! Upstream: symfony/sweego-notifier Tests/SweegoTransportFactoryTest.php

use php2rs_rustfony_sweego_notifier::SweegoTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> SweegoTransportFactory {
    SweegoTransportFactory::default()
}

#[rstest]
#[case::d0(
    "sweego://host.test?region=REGION&campaign_type=CAMPAIGN_TYPE&bat=0&shorten_urls=1&shorten_with_protocol=1",
    "sweego://apiKey@host.test?region=REGION&campaign_type=CAMPAIGN_TYPE"
)]
#[case::d1(
    "sweego://host.test?region=REGION&campaign_type=CAMPAIGN_TYPE&bat=0&shorten_urls=0&shorten_with_protocol=0",
    "sweego://apiKey@host.test?region=REGION&campaign_type=CAMPAIGN_TYPE&bat=false&shorten_urls=false&shorten_with_protocol=false"
)]
fn testCreate(factory: SweegoTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "sweego://apiKey@default")]
#[case::d1(false, "somethingElse://apiKey@default")]
fn testSupports(factory: SweegoTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://apiKey@default", None)]
fn testUnsupportedSchemeException(
    factory: SweegoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_region("sweego://apiKey@default?campaign_type=CAMPAIGN_TYPE", None)]
#[case::missing_option_campaign_type("sweego://apiKey@default?region=REGION", None)]
fn testMissingRequiredOptionException(
    factory: SweegoTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
