//! Upstream: symfony/fake-sms-notifier Tests/FakeSmsTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_fake_sms_notifier::FakeSmsTransportFactory;
use psr_log::{LoggerInterface, NullLogger};
use rstest::{fixture, rstest};
use symfony_mailer::transport::NullTransport;
use symfony_mailer::{Mailer, MailerInterface};
use symfony_notifier::test::{DummyMailer, abstract_transport_factory_test_case as test_case};
use symfony_notifier::transport::{Dsn, TransportFactoryInterface};

const LOGIC_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\LogicException";

#[fixture]
fn factory() -> FakeSmsTransportFactory {
    FakeSmsTransportFactory::new(
        Some(Arc::new(Mailer::new(Arc::new(NullTransport::new(
            None, None,
        ))))),
        Some(Arc::new(NullLogger)),
        None,
        None,
    )
}

/// `$this->createStub(MailerInterface::class)`.
fn mailer_stub() -> Arc<dyn MailerInterface> {
    Arc::new(DummyMailer::default())
}

/// `$this->createStub(LoggerInterface::class)`.
fn logger_stub() -> Arc<dyn LoggerInterface> {
    Arc::new(NullLogger)
}

fn dsn(dsn: &str) -> Dsn {
    Dsn::new(dsn).unwrap()
}

#[test]
fn testMissingRequiredMailerDependency() {
    let factory = FakeSmsTransportFactory::new(None, Some(logger_stub()), None, None);
    let error = factory
        .create(&dsn(
            "fakesms+email://default?to=recipient@email.net&from=sender@email.net",
        ))
        .err()
        .unwrap();

    assert!(error.is_a(LOGIC_EXCEPTION));
    assert!(error.message().contains("Cannot create a transport for scheme \"fakesms+email\" without providing an implementation of \"Symfony\\Component\\Mailer\\MailerInterface\"."));
}

#[test]
fn testMissingRequiredDependency() {
    let factory = FakeSmsTransportFactory::new(Some(mailer_stub()), None, None, None);
    let error = factory
        .create(&dsn("fakesms+logger://default"))
        .err()
        .unwrap();

    assert!(error.is_a(LOGIC_EXCEPTION));
    assert!(error.message().contains("Cannot create a transport for scheme \"fakesms+logger\" without providing an implementation of \"Psr\\Log\\LoggerInterface\"."));
}

#[test]
fn testMissingOptionalLoggerDependency() {
    let factory = FakeSmsTransportFactory::new(Some(mailer_stub()), None, None, None);
    let transport = factory
        .create(&dsn(
            "fakesms+email://default?to=recipient@email.net&from=sender@email.net",
        ))
        .unwrap();

    assert_eq!(
        "fakesms+email://default?to=recipient@email.net&from=sender@email.net",
        transport.to_string()
    );
}

#[test]
fn testMissingOptionalMailerDependency() {
    let factory = FakeSmsTransportFactory::new(None, Some(logger_stub()), None, None);
    let transport = factory.create(&dsn("fakesms+logger://default")).unwrap();

    assert_eq!("fakesms+logger://default", transport.to_string());
}

#[rstest]
#[case::d0(
    "fakesms+email://default?to=recipient@email.net&from=sender@email.net",
    "fakesms+email://default?to=recipient@email.net&from=sender@email.net"
)]
#[case::d1(
    "fakesms+email://mailchimp?to=recipient@email.net&from=sender@email.net",
    "fakesms+email://mailchimp?to=recipient@email.net&from=sender@email.net"
)]
#[case::d2("fakesms+logger://default", "fakesms+logger://default")]
fn testCreate(factory: FakeSmsTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    true,
    "fakesms+email://default?to=recipient@email.net&from=sender@email.net"
)]
#[case::d1(
    false,
    "somethingElse://default?to=recipient@email.net&from=sender@email.net"
)]
fn testSupports(factory: FakeSmsTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "somethingElse://default?to=recipient@email.net&from=sender@email.net",
    None
)]
fn testUnsupportedSchemeException(
    factory: FakeSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_from("fakesms+email://default?to=recipient@email.net", None)]
#[case::missing_to("fakesms+email://default?from=recipient@email.net", None)]
fn testIncompleteDsnException(
    factory: FakeSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("fakesms+email://default?to=recipient@email.net", None)]
#[case::missing_option_to("fakesms+email://default?from=sender@email.net", None)]
fn testMissingRequiredOptionException(
    factory: FakeSmsTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
