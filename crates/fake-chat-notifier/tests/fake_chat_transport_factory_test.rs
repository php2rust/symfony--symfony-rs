//! Upstream: symfony/fake-chat-notifier Tests/FakeChatTransportFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_fake_chat_notifier::FakeChatTransportFactory;
use psr_log::{LoggerInterface, NullLogger};
use rstest::{fixture, rstest};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};
use symfony_mailer::transport::NullTransport;
use symfony_mailer::{Mailer, MailerInterface};
use symfony_notifier::test::{DummyMailer, abstract_transport_factory_test_case as test_case};
use symfony_notifier::transport::{Dsn, TransportFactoryInterface};

const LOGIC_EXCEPTION: &str = "Symfony\\Component\\Notifier\\Exception\\LogicException";

#[fixture]
fn factory() -> FakeChatTransportFactory {
    FakeChatTransportFactory::new(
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
    let factory = FakeChatTransportFactory::new(None, Some(logger_stub()), None, None);
    let error = factory
        .create(&dsn(
            "fakechat+email://default?to=recipient@email.net&from=sender@email.net",
        ))
        .err()
        .unwrap();

    assert!(error.is_a(LOGIC_EXCEPTION));
    assert!(error.message().contains("Cannot create a transport for scheme \"fakechat+email\" without providing an implementation of \"Symfony\\Component\\Mailer\\MailerInterface\"."));
}

#[test]
fn testMissingRequiredLoggerDependency() {
    let factory = FakeChatTransportFactory::new(Some(mailer_stub()), None, None, None);
    let error = factory
        .create(&dsn("fakechat+logger://default"))
        .err()
        .unwrap();

    assert!(error.is_a(LOGIC_EXCEPTION));
    assert!(error.message().contains("Cannot create a transport for scheme \"fakechat+logger\" without providing an implementation of \"Psr\\Log\\LoggerInterface\"."));
}

#[test]
fn testMissingOptionalLoggerDependency() {
    let factory = FakeChatTransportFactory::new(Some(mailer_stub()), None, None, None);
    let transport = factory
        .create(&dsn(
            "fakechat+email://default?to=recipient@email.net&from=sender@email.net",
        ))
        .unwrap();

    assert_eq!(
        "fakechat+email://default?to=recipient@email.net&from=sender@email.net",
        transport.to_string()
    );
}

#[test]
fn testMissingOptionalMailerDependency() {
    let factory = FakeChatTransportFactory::new(None, Some(logger_stub()), None, None);
    let transport = factory.create(&dsn("fakechat+logger://default")).unwrap();

    assert_eq!("fakechat+logger://default", transport.to_string());
}

/// The anonymous `EventDispatcherInterface` of the contracts.
struct ContractsDispatcher;

impl EventDispatcherInterface for ContractsDispatcher {
    fn dispatch(
        &self,
        _event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> Result<(), Throwable> {
        Ok(())
    }
}

#[test]
fn testTheEventDispatcherOfTheContractsIsAccepted() {
    let factory = FakeChatTransportFactory::new(
        Some(mailer_stub()),
        Some(logger_stub()),
        Some(Arc::new(ContractsDispatcher)),
        None,
    );

    assert_eq!(
        "fakechat+logger://default",
        factory
            .create(&dsn("fakechat+logger://default"))
            .unwrap()
            .to_string()
    );
    assert_eq!(
        "fakechat+email://default?to=recipient@email.net&from=sender@email.net",
        factory
            .create(&dsn(
                "fakechat+email://default?to=recipient@email.net&from=sender@email.net"
            ))
            .unwrap()
            .to_string()
    );
}

#[rstest]
#[case::d0(
    "fakechat+email://default?to=recipient@email.net&from=sender@email.net",
    "fakechat+email://default?to=recipient@email.net&from=sender@email.net"
)]
#[case::d1(
    "fakechat+email://mailchimp?to=recipient@email.net&from=sender@email.net",
    "fakechat+email://mailchimp?to=recipient@email.net&from=sender@email.net"
)]
#[case::d2("fakechat+logger://default", "fakechat+logger://default")]
fn testCreate(factory: FakeChatTransportFactory, #[case] expected: &str, #[case] dsn: &str) {
    test_case::create(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    true,
    "fakechat+email://default?to=recipient@email.net&from=sender@email.net"
)]
#[case::d1(
    false,
    "somethingElse://default?to=recipient@email.net&from=sender@email.net"
)]
fn testSupports(factory: FakeChatTransportFactory, #[case] expected: bool, #[case] dsn: &str) {
    test_case::supports(&factory, expected, dsn);
}

#[rstest]
#[case::d0(
    "somethingElse://default?to=recipient@email.net&from=sender@email.net",
    None
)]
fn testUnsupportedSchemeException(
    factory: FakeChatTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::unsupported_scheme_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_from("fakechat+email://default?to=recipient@email.net", None)]
#[case::missing_to("fakechat+email://default?from=recipient@email.net", None)]
fn testIncompleteDsnException(
    factory: FakeChatTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::incomplete_dsn_exception(&factory, dsn, message);
}

#[rstest]
#[case::missing_option_from("fakechat+email://default?to=recipient@email.net", None)]
#[case::missing_option_to("fakechat+email://default?from=sender@email.net", None)]
fn testMissingRequiredOptionException(
    factory: FakeChatTransportFactory,
    #[case] dsn: &str,
    #[case] message: Option<&str>,
) {
    test_case::missing_required_option_exception(&factory, dsn, message);
}
