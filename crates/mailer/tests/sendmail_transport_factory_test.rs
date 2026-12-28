//! Upstream: symfony/mailer Tests/Transport/SendmailTransportFactoryTest.php
//! (and the tests of Test/AbstractTransportFactoryTestCase.php)
//!
//! `assertEquals()` of two transports compares their properties: here
//! their `Debug` text, which lists them.

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_mailer::transport::{
    AbstractTransportFactory, Dsn, SendmailTransport, SendmailTransportFactory,
    TransportFactoryInterface,
};
use psr_log::NullLogger;
use rstest::rstest;

/// `getFactory()`.
fn get_factory() -> SendmailTransportFactory {
    SendmailTransportFactory::new(AbstractTransportFactory::new(
        None,
        Some(Arc::new(NullLogger)),
    ))
}

fn dsn(scheme: &str, options: PhpArray) -> Dsn {
    Dsn::new(scheme, "default", None, None, None, options)
}

fn sendmail(command: Option<&str>) -> SendmailTransport {
    SendmailTransport::new(command, None, Some(Arc::new(NullLogger))).unwrap()
}

#[rstest]
#[case::sendmail_smtp(dsn("sendmail+smtp", PhpArray::new()), true)]
fn testSupports(#[case] dsn: Dsn, #[case] supports: bool) {
    assert_eq!(supports, get_factory().supports(&dsn));
}

#[rstest]
#[case::default(dsn("sendmail+smtp", PhpArray::new()), sendmail(None))]
#[case::command(
    dsn("sendmail+smtp", php_array!["command" => "/usr/sbin/sendmail -oi -t"]),
    sendmail(Some("/usr/sbin/sendmail -oi -t"))
)]
fn testCreate(#[case] dsn: Dsn, #[case] transport: SendmailTransport) {
    let created = get_factory().create_sendmail(&dsn).expect("a transport");
    assert_eq!(format!("{transport:?}"), format!("{created:?}"));
}

#[rstest]
#[case::sendmail_http(
    dsn("sendmail+http", PhpArray::new()),
    "The \"sendmail+http\" scheme is not supported; supported schemes for mailer \"sendmail\" are: \"sendmail\", \"sendmail+smtp\"."
)]
fn testUnsupportedSchemeException(#[case] dsn: Dsn, #[case] message: &str) {
    let Err(error) = get_factory().create(&dsn) else {
        panic!("an unsupported scheme");
    };
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\UnsupportedSchemeException"));
    assert!(error.message().contains(message), "{}", error.message());
}
