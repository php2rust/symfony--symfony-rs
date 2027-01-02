//! Upstream: symfony/mailer Tests/Transport/Smtp/EsmtpTransportTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::exception::{Class, Error};
use php2rs_rustfony_mailer::transport::TransportInterface;
use php2rs_rustfony_mailer::transport::smtp::auth::{
    CramMd5Authenticator, LoginAuthenticator, XOAuth2Authenticator,
};
use php2rs_rustfony_mailer::transport::smtp::{EsmtpClient, EsmtpTransport};
use symfony_mime::Email;
use symfony_mime::part::Body;

use super::dummy_stream::{DummyStream, Variant};

/// `new EsmtpTransport('localhost', 0, null, null, null, $stream)`.
fn transport(stream: &DummyStream) -> EsmtpTransport {
    EsmtpTransport::new("localhost", 0, None, None, None, Some(stream.boxed()), None)
}

/// An e-mail from `from` to `to` with the text `.`.
fn message(from: &str, to: &str) -> SharedMessage {
    let mut message = Email::new(None, None);
    message.from([from]).expect("from");
    message.add_to([to]).expect("to");
    message.text(Some(Body::from(".")), "utf-8").expect("text");
    SharedMessage::new(message)
}

fn commands(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|l| (*l).to_owned()).collect()
}

#[test]
fn testToString() {
    let t = EsmtpTransport::default();
    assert_eq!("smtp://localhost", t.to_string());

    // OpenSSL is always there
    let t = EsmtpTransport::new("example.com", 0, None, None, None, None, None);
    assert_eq!("smtps://example.com", t.to_string());

    let t = EsmtpTransport::new("example.com", 2525, None, None, None, None, None);
    assert_eq!("smtp://example.com:2525", t.to_string());

    let t = EsmtpTransport::new("example.com", 0, Some(true), None, None, None, None);
    assert_eq!("smtps://example.com", t.to_string());

    let t = EsmtpTransport::new("example.com", 0, Some(false), None, None, None, None);
    assert_eq!("smtp://example.com", t.to_string());

    let t = EsmtpTransport::new("example.com", 466, Some(true), None, None, None, None);
    assert_eq!("smtps://example.com:466", t.to_string());
}

/// `CustomEsmtpTransport::executeCommand()`.
fn custom_execute_command(
    client: &mut EsmtpClient<'_>,
    command: &[u8],
    codes: &[i64],
) -> php2rs_rustfony_mailer::Result<Vec<u8>> {
    let has_dsn = client
        .get_capabilities()
        .iter()
        .any(|(name, _)| name == "DSN");
    let insert = |extension: &[u8]| {
        let mut changed = command[..command.len() - 2].to_vec();
        changed.extend_from_slice(extension);
        changed.extend_from_slice(&command[command.len() - 2..]);
        changed
    };
    let command = if command.starts_with(b"MAIL FROM:") && has_dsn {
        insert(b" RET=HDRS")
    } else if command.starts_with(b"RCPT TO:") && has_dsn {
        insert(b" NOTIFY=FAILURE")
    } else {
        command.to_vec()
    };
    let mut response = client.parent_execute_command(&command, codes)?;
    if command.starts_with(b"EHLO ") {
        response.extend_from_slice(b"250 DSN\r\n");
    }
    Ok(response)
}

/// `SmtpUtf8EsmtpTransport::executeCommand()`.
fn smtp_utf8_execute_command(
    client: &mut EsmtpClient<'_>,
    command: &[u8],
    codes: &[i64],
) -> php2rs_rustfony_mailer::Result<Vec<u8>> {
    let mut response = client.parent_execute_command(command, codes)?;
    if command.starts_with(b"EHLO ") {
        response.extend_from_slice(b"250 SMTPUTF8\r\n");
    }
    Ok(response)
}

#[test]
fn testExtensibility() {
    let stream = DummyStream::default();
    let transport = transport(&stream).with_command_hook(Arc::new(custom_execute_command));

    transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .expect("sent");

    assert!(stream.has_command("MAIL FROM:<sender@example.org> RET=HDRS\r\n"));
    assert!(stream.has_command("RCPT TO:<recipient@example.org> NOTIFY=FAILURE\r\n"));
}

#[test]
fn testSmtpUtf8() {
    let stream = DummyStream::default();
    let transport = transport(&stream).with_command_hook(Arc::new(smtp_utf8_execute_command));

    transport
        .send(&message("info@dømi.fo", "dømi@dømi.fo"), None)
        .expect("sent");

    assert!(stream.has_command("MAIL FROM:<info@xn--dmi-0na.fo> SMTPUTF8\r\n"));
    assert!(stream.has_command("RCPT TO:<dømi@xn--dmi-0na.fo>\r\n"));
}

#[test]
fn testMissingSmtpUtf8() {
    let stream = DummyStream::default();
    let transport = transport(&stream);

    let error = transport
        .send(&message("info@dømi.fo", "dømi@dømi.fo"), None)
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
    assert_eq!(
        "The SMTP server does not support the SMTPUTF8 extension required to send to addresses with non-ASCII characters in their local-part.",
        error.message()
    );
}

/// `HeloOnlyEsmtpTransport::executeCommand()`.
fn helo_only_execute_command(
    client: &mut EsmtpClient<'_>,
    command: &[u8],
    codes: &[i64],
) -> php2rs_rustfony_mailer::Result<Vec<u8>> {
    if command.starts_with(b"EHLO ") {
        return Err(Error::new(
            Class::UnexpectedResponse,
            "Expected response code \"250\" but got code \"502\", with message \"502 5.5.2 Command not implemented\".",
        )
        .with_code(502));
    }
    client.parent_execute_command(command, codes)
}

#[test]
fn testMissingSmtpUtf8WhenServerRejectsEhlo() {
    let stream = DummyStream::default();
    let transport = transport(&stream).with_command_hook(Arc::new(helo_only_execute_command));

    let error = transport
        .send(&message("info@dømi.fo", "dømi@dømi.fo"), None)
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));
}

#[test]
fn testCapabilitiesAreResetWhenServerRejectsEhloOnReconnect() {
    let stream = DummyStream::default();
    // SmtpUtf8ThenHeloOnlyEsmtpTransport
    let reject_ehlo = Arc::new(AtomicBool::new(false));
    let rejects = reject_ehlo.clone();
    let transport = transport(&stream).with_command_hook(Arc::new(
        move |client: &mut EsmtpClient<'_>, command: &[u8], codes: &[i64]| {
            if rejects.load(Ordering::SeqCst) {
                helo_only_execute_command(client, command, codes)
            } else {
                smtp_utf8_execute_command(client, command, codes)
            }
        },
    ));
    let message = message("info@dømi.fo", "dømi@dømi.fo");

    transport.send(&message, None).expect("sent");
    assert!(stream.has_command("MAIL FROM:<info@xn--dmi-0na.fo> SMTPUTF8\r\n"));

    transport.stop().expect("stopped");
    reject_ehlo.store(true, Ordering::SeqCst);
    stream.clear_commands();

    let error = transport.send(&message, None).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException"));

    assert_eq!(commands(&["HELO [127.0.0.1]\r\n"]), stream.commands_text());
}

#[test]
fn testSmtpUtf8FallbackToIDN() {
    let stream = DummyStream::default();
    let transport = transport(&stream);

    // UTF8 only in the domain
    transport
        .send(&message("info@dømi.fo", "example@example.com"), None)
        .expect("sent");

    assert!(stream.has_command("MAIL FROM:<info@xn--dmi-0na.fo>\r\n"));
    assert!(stream.has_command("RCPT TO:<example@example.com>\r\n"));
}

#[test]
fn testConstructorWithDefaultAuthenticators() {
    let stream = DummyStream::default();
    let transport = transport(&stream);
    transport.set_username("testuser");
    transport.set_password("p4ssw0rd");

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .expect_err("Symfony\\Component\\Mailer\\Exception\\TransportException to be thrown");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().starts_with(
        "Failed to authenticate on SMTP server with username \"testuser\" using the following authenticators: \"CRAM-MD5\", \"PLAIN\", \"LOGIN\", \"XOAUTH2\"."
    ));

    assert_eq!(
        commands(&[
            "EHLO [127.0.0.1]\r\n",
            "AUTH CRAM-MD5\r\n",
            "dGVzdHVzZXIgNTdlYzg2ODM5OWZhZThjY2M5OWFhZGVjZjhiZTAwNmY=\r\n",
            "RSET\r\n",
            "AUTH PLAIN dGVzdHVzZXIAdGVzdHVzZXIAcDRzc3cwcmQ=\r\n",
            "RSET\r\n",
            "AUTH LOGIN\r\n",
            "dGVzdHVzZXI=\r\n",
            "cDRzc3cwcmQ=\r\n",
            "RSET\r\n",
            "AUTH XOAUTH2 dXNlcj10ZXN0dXNlcgFhdXRoPUJlYXJlciBwNHNzdzByZAEB\r\n",
            "RSET\r\n",
        ]),
        stream.commands_text()
    );
}

#[test]
fn testConstructorWithRedefinedAuthenticators() {
    let stream = DummyStream::default();
    let transport = EsmtpTransport::new(
        "localhost",
        0,
        None,
        None,
        None,
        Some(stream.boxed()),
        Some(vec![
            Arc::new(CramMd5Authenticator),
            Arc::new(LoginAuthenticator),
        ]),
    );
    transport.set_username("testuser");
    transport.set_password("p4ssw0rd");

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .expect_err("Symfony\\Component\\Mailer\\Exception\\TransportException to be thrown");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().starts_with(
        "Failed to authenticate on SMTP server with username \"testuser\" using the following authenticators: \"CRAM-MD5\", \"LOGIN\"."
    ));

    assert_eq!(
        commands(&[
            "EHLO [127.0.0.1]\r\n",
            "AUTH CRAM-MD5\r\n",
            "dGVzdHVzZXIgNTdlYzg2ODM5OWZhZThjY2M5OWFhZGVjZjhiZTAwNmY=\r\n",
            "RSET\r\n",
            "AUTH LOGIN\r\n",
            "dGVzdHVzZXI=\r\n",
            "cDRzc3cwcmQ=\r\n",
            "RSET\r\n",
        ]),
        stream.commands_text()
    );
}

#[test]
fn testSetAuthenticators() {
    let stream = DummyStream::default();
    let transport = transport(&stream);
    transport.set_username("testuser");
    transport.set_password("p4ssw0rd");
    transport.set_authenticators(vec![Arc::new(XOAuth2Authenticator)]);

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .expect_err("Symfony\\Component\\Mailer\\Exception\\TransportException to be thrown");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().starts_with(
        "Failed to authenticate on SMTP server with username \"testuser\" using the following authenticators: \"XOAUTH2\"."
    ));

    assert_eq!(
        commands(&[
            "EHLO [127.0.0.1]\r\n",
            "AUTH XOAUTH2 dXNlcj10ZXN0dXNlcgFhdXRoPUJlYXJlciBwNHNzdzByZAEB\r\n",
            "RSET\r\n",
        ]),
        stream.commands_text()
    );
}

#[test]
fn testAuthenticationWithCredentialsEqualToZero() {
    let stream = DummyStream::default();
    let transport = EsmtpTransport::new(
        "localhost",
        0,
        None,
        None,
        None,
        Some(stream.boxed()),
        Some(vec![Arc::new(XOAuth2Authenticator)]),
    );
    transport.set_username("0");
    transport.set_password("0");

    let error = transport.start().expect_err("the credentials are refused");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("Failed to authenticate on SMTP server with username \"0\""),
        "{error}"
    );
}

#[test]
fn testXOAuth2AnswersTheErrorChallengeWithAnEmptyResponse() {
    let stream = DummyStream::new(Variant::XOAuth2ErrorChallenge);
    let transport = transport(&stream);
    transport.set_username("testuser");
    transport.set_password("p4ssw0rd");
    transport.set_authenticators(vec![Arc::new(XOAuth2Authenticator)]);

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .expect_err("the credentials are refused");
    assert!(
        error.message().contains(
            "Authenticator \"XOAUTH2\" returned \"Expected response code \"235\" but got code \"535\", with message \"535 5.7.8 Username and Password not accepted.\""
        ),
        "{error}"
    );
    assert_eq!(535, error.code());

    assert_eq!(
        commands(&[
            "EHLO [127.0.0.1]\r\n",
            "AUTH XOAUTH2 dXNlcj10ZXN0dXNlcgFhdXRoPUJlYXJlciBwNHNzdzByZAEB\r\n",
            "\r\n",
            "RSET\r\n",
        ]),
        stream.commands_text()
    );
}

#[test]
fn testConstructorWithEmptyAuthenticator() {
    let stream = DummyStream::default();
    let transport = transport(&stream);
    transport.set_username("testuser");
    transport.set_password("p4ssw0rd");
    // if no authenticators defined, then there needs to be a TransportException
    transport.set_authenticators(Vec::new());

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .expect_err("Symfony\\Component\\Mailer\\Exception\\TransportException to be thrown");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().starts_with(
        "Failed to find an authenticator supported by the SMTP server, which currently supports: \"plain\", \"login\", \"cram-md5\", \"xoauth2\"."
    ));
    assert_eq!(504, error.code());
}

#[test]
fn testSocketTimeout() {
    let stream = DummyStream::default();
    let transport = transport(&stream);
    transport.set_username("testuser");
    transport.set_password("timedout");
    transport.set_authenticators(vec![Arc::new(LoginAuthenticator)]);

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .expect_err("Symfony\\Component\\Mailer\\Exception\\TransportException to be thrown");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .starts_with("Connection to \"localhost\" timed out.")
    );

    assert_eq!(
        commands(&[
            "EHLO [127.0.0.1]\r\n",
            "AUTH LOGIN\r\n",
            "dGVzdHVzZXI=\r\n",
            "dGltZWRvdXQ=\r\n",
        ]),
        stream.commands_text()
    );
}

#[test]
fn testRequireTls() {
    let stream = DummyStream::default();
    let transport = transport(&stream);
    transport.set_require_tls(true);

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(
        "TLS required but neither TLS or STARTTLS are in use.",
        error.message()
    );
}

#[test]
fn testRequireTlsWhenServerRejectsEhlo() {
    let stream = DummyStream::default();
    let transport = transport(&stream).with_command_hook(Arc::new(helo_only_execute_command));
    transport.set_require_tls(true);

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(
        "TLS required but neither TLS or STARTTLS are in use.",
        error.message()
    );

    assert_eq!(commands(&[]), stream.commands_text());
}

#[test]
fn testStartTlsFailsWhenTheServerSendsDataBeforeTheHandshake() {
    let stream = DummyStream::new(Variant::PendingDataAfterStartTls);
    let transport = transport(&stream);
    transport.set_require_tls(true);

    let error = transport
        .send(
            &message("sender@example.org", "recipient@example.org"),
            None,
        )
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!(
        "Unable to connect with STARTTLS: the server sent unexpected data before the TLS handshake.",
        error.message()
    );

    assert!(!stream.tls_started());
    assert_eq!(
        commands(&["EHLO [127.0.0.1]\r\n", "STARTTLS\r\n"]),
        stream.commands_text()
    );
}
