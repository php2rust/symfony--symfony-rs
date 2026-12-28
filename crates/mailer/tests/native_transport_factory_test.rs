//! Upstream: symfony/mailer Tests/Transport/NativeTransportFactoryTest.php
//!
//! Upstream replaces `ini_get()` in the factory's namespace; here the
//! factory is given the fake configuration as its `ini_get()`.

use std::any::Any;
use std::sync::Arc;

#[cfg(windows)]
use php2rs_rustfony_mailer::transport::smtp::SmtpTransport;
#[cfg(windows)]
use php2rs_rustfony_mailer::transport::smtp::stream::{SocketStream, Stream};
use php2rs_rustfony_mailer::transport::{
    AbstractTransportFactory, Dsn, NativeTransportFactory, SendmailTransport,
    TransportFactoryInterface,
};
use rstest::rstest;

/// A factory whose `ini_get()` reads `configuration`.
fn factory(configuration: &[(&str, &str)]) -> NativeTransportFactory {
    let configuration: Vec<(String, String)> = configuration
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    NativeTransportFactory::with_ini_get(
        AbstractTransportFactory::default(),
        Arc::new(move |key| {
            configuration
                .iter()
                .find(|(k, _)| k == key)
                .map_or_else(String::new, |(_, v)| v.clone())
        }),
    )
}

#[test]
fn testCreateWithNotSupportedScheme() {
    let sut = NativeTransportFactory::new(AbstractTransportFactory::default());
    let Err(error) = sut.create(&Dsn::from_string("sendmail://default").unwrap()) else {
        panic!("an unsupported scheme");
    };
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\UnsupportedSchemeException"));
    assert!(
        error
            .message()
            .contains("The \"sendmail\" scheme is not supported")
    );
}

#[test]
fn testCreateSendmailWithNoSendmailPath() {
    if cfg!(windows) {
        // markTestSkipped: This test cannot run on Windows.
        return;
    }
    let sut = factory(&[]);
    let Err(error) = sut.create(&Dsn::from_string("native://default").unwrap()) else {
        panic!("an exception");
    };
    assert!(error.message().contains("sendmail_path is not configured"));
}

#[rstest]
#[case::no_host_no_port("", "")]
#[case::no_port("localhost", "")]
#[case::no_host("", "25")]
fn testCreateSendmailWithNoHostOrNoPort(#[case] smtp: &str, #[case] smtp_port: &str) {
    if !cfg!(windows) {
        // markTestSkipped: This test only run on Windows.
        return;
    }
    let sut = factory(&[
        ("sendmail_path", ""),
        ("smtp", smtp),
        ("smtp_port", smtp_port),
    ]);
    let Err(error) = sut.create(&Dsn::from_string("native://default").unwrap()) else {
        panic!("an exception");
    };
    assert!(
        error
            .message()
            .contains("smtp or smtp_port is not configured")
    );
}

/// The rows `provideCreate()` adds on Windows.
#[cfg(windows)]
#[rstest]
#[case::smtp("25", false)]
#[case::smtps("465", true)]
fn testCreate_on_windows(#[case] smtp_port: &str, #[case] tls: bool) {
    let mut stream = SocketStream::new()
        .with_host("myhost.tld")
        .with_port(smtp_port.parse().unwrap());
    if !tls {
        stream.disable_tls();
    }
    let expected = SmtpTransport::new(Some(Box::new(stream)), None, None);
    let sut = factory(&[
        ("sendmail_path", ""),
        ("SMTP", "myhost.tld"),
        ("smtp_port", smtp_port),
    ]);
    let transport = sut
        .create(&Dsn::from_string("native://default").unwrap())
        .unwrap();
    let transport: &dyn Any = &*transport;
    let transport = transport
        .downcast_ref::<SmtpTransport>()
        .expect("an SmtpTransport");
    assert_eq!(format!("{expected:?}"), format!("{transport:?}"));
}

#[rstest]
#[case::sendmail("native://default", "/usr/sbin/sendmail -t -i", "", "")]
fn testCreate(
    #[case] dsn: &str,
    #[case] sendmail_path: &str,
    #[case] smtp: &str,
    #[case] smtp_port: &str,
) {
    let expected = SendmailTransport::new(Some("/usr/sbin/sendmail -t -i"), None, None).unwrap();
    let sut = factory(&[
        ("sendmail_path", sendmail_path),
        ("SMTP", smtp),
        ("smtp_port", smtp_port),
    ]);
    let transport = sut.create(&Dsn::from_string(dsn).unwrap()).unwrap();
    let transport: &dyn Any = &*transport;
    let transport = transport
        .downcast_ref::<SendmailTransport>()
        .expect("a SendmailTransport");
    assert_eq!(format!("{expected:?}"), format!("{transport:?}"));
}
