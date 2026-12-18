//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Tests\Transport\AhaSendSmtpTransportTest.php.
//!
//! Upstream: symfony/aha-send-mailer Tests/Transport/AhaSendSmtpTransportTest.php

use symfony_aha_send_mailer::transport::AhaSendSmtpTransport;
use symfony_mailer::header::TagHeader;
use symfony_mailer::transport::TransportInterface;
use symfony_mailer::transport::smtp::stream::{AbstractStream, Stream};
use symfony_mailer::{Result, SharedMessage};
use symfony_mime::Email;
use symfony_mime::part::Body;

/// The test's anonymous `AbstractStream`: an `AhaSend` server that answers
/// the message with `250 OK ids=...`.
#[derive(Debug)]
struct AhaSendStream {
    base: AbstractStream,
    reply: String,
}

impl Stream for AhaSendStream {
    fn base(&mut self) -> &mut AbstractStream {
        &mut self.base
    }

    fn initialize(&mut self) -> Result<()> {
        "220 send.ahasend.com ESMTP".clone_into(&mut self.reply);
        Ok(())
    }

    fn write(&mut self, bytes: &[u8], _debug: bool) -> Result<()> {
        let reply = if bytes.starts_with(b"DATA") {
            "354 Go ahead"
        } else if bytes == b"\r\n.\r\n" {
            "250 OK ids=d7ef132b5d7711eea8c8000c29c33806"
        } else {
            "250 OK"
        };
        reply.clone_into(&mut self.reply);
        Ok(())
    }

    fn read_line(&mut self) -> Result<Vec<u8>> {
        Ok(format!("{}\r\n", self.reply).into_bytes())
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }

    fn is_tls(&self) -> bool {
        true
    }

    fn read_connection_description(&self) -> String {
        "send.ahasend.com".to_owned()
    }
}

/// The ids of the `/^Message-ID: <([^>]++)>\r$/m` lines of `message`.
fn message_id_lines(message: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(message)
        .split('\n')
        .filter_map(|line| {
            let id = line.strip_prefix("Message-ID: <")?.strip_suffix(">\r")?;
            (!id.is_empty() && !id.contains('>')).then(|| id.to_owned())
        })
        .collect()
}

#[test]
fn testTheMessageIdIsTheMessageIdHeaderWithoutAngleBrackets() {
    let transport = AhaSendSmtpTransport::new("USERNAME", "PASSWORD", None, None);
    // (new \ReflectionProperty(SmtpTransport::class, 'stream'))->setValue($transport, $stream)
    transport.smtp().set_stream(Box::new(AhaSendStream {
        base: AbstractStream::new(),
        reply: String::new(),
    }));

    let mut email = Email::new(None, None);
    email.from(["foo@example.com"]).expect("from");
    email.to(["bar@example.com"]).expect("to");
    email
        .text(Some(Body::from("Test email body")), "utf-8")
        .expect("text");
    let sent_message = transport
        .send(&SharedMessage::new(email), None)
        .expect("sent")
        .expect("a sent message");

    let matches = message_id_lines(&sent_message.to_string().expect("the message"));
    assert_eq!(1, matches.len());
    assert_eq!(Some(matches[0].as_str()), sent_message.get_message_id());
}

#[test]
fn testCustomHeader() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add_text_header("foo", "bar")
        .expect("header");

    AhaSendSmtpTransport::add_aha_send_headers(email.get_headers_mut()).expect("headers");

    assert_eq!(1, email.get_headers().all().count());
    assert_eq!(
        b"foo: bar".to_vec(),
        email
            .get_headers()
            .get("FOO")
            .expect("the header")
            .to_string()
            .expect("a header line")
    );
}

#[test]
fn testMultipleTags() {
    let mut email = Email::new(None, None);
    email
        .get_headers_mut()
        .add(TagHeader::create("tag1").expect("tag"))
        .expect("add");
    email
        .get_headers_mut()
        .add(TagHeader::create("tag2").expect("tag"))
        .expect("add");

    AhaSendSmtpTransport::add_aha_send_headers(email.get_headers_mut()).expect("headers");

    assert_eq!(
        b"AhaSend-Tags: tag1,tag2".to_vec(),
        email
            .get_headers()
            .get("AhaSend-Tags")
            .expect("the header")
            .to_string()
            .expect("a header line")
    );
}
