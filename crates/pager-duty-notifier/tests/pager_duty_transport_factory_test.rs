//! Upstream: symfony/pager-duty-notifier Tests/PagerDutyTransportFactoryTest.php

use php2rs_rustfony_pager_duty_notifier::PagerDutyTransportFactory;
use rstest::{fixture, rstest};
use symfony_notifier::test::abstract_transport_factory_test_case as test_case;

#[fixture]
fn factory() -> PagerDutyTransportFactory {
    PagerDutyTransportFactory::default()
}

#[rstest]
#[case::d0(
    "pagerduty://subdomain.pagerduty.com",
    "pagerduty://token@subdomain.pagerduty.com"
)]
#[case::d1(
    "pagerduty://subdomain.eu.pagerduty.com",
    "pagerduty://token@subdomain.eu.pagerduty.com"
)]
#[case::d2(
    "pagerduty://subdomain.pagerduty.com:8080",
    "pagerduty://token@subdomain.pagerduty.com:8080"
)]
fn testCreate(factory: PagerDutyTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(true, "pagerduty://host")]
#[case::d1(false, "somethingElse://host")]
fn testSupports(factory: PagerDutyTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0("somethingElse://token@host", None)]
fn testUnsupportedSchemeException(
    factory: PagerDutyTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_token("pagerduty://@host", None)]
#[case::wrong_host("pagerduty://token@host.com", None)]
fn testIncompleteDsnException(
    factory: PagerDutyTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}
