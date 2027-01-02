//! Upstream: symfony/mailer Tests/Transport/SendmailTransportTest.php
//!
//! The fake sendmail commands are shell scripts (`tests/fixtures/*.sh`)
//! with the PHP fixtures' behaviour. Each test copies them to a directory
//! of its own, where they write `sendmail_args`, so that the tests can run
//! at the same time (upstream's file is in `sys_get_temp_dir()`).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fmt, fs};

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_mailer::envelope::Recipient;
use php2rs_rustfony_mailer::transport::smtp::SmtpTransport;
use php2rs_rustfony_mailer::transport::smtp::stream::{ProcessStream, Stream as _};
use php2rs_rustfony_mailer::transport::{SendmailTransport, TransportInterface};
use php2rs_rustfony_mailer::{Envelope, EnvelopeRef, Result, SentMessage, SharedMessage};
use symfony_mime::Email;
use symfony_mime::part::Body;
use symfony_rate_limiter::RateLimiterFactory;
use symfony_rate_limiter::storage::in_memory_storage::InMemoryStorage;

use crate::smtp::dummy_stream::DummyStream;
use crate::support::{address, interactive_sendmail};

/// A directory with the fake sendmail scripts.
struct Fixtures {
    dir: PathBuf,
}

impl Fixtures {
    fn new() -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "symfony-mailer-sendmail-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&dir).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        for script in ["fake-sendmail.sh", "fake-failing-sendmail.sh"] {
            fs::copy(source.join(script), dir.join(script)).unwrap();
        }
        Self { dir }
    }

    fn script(&self, name: &str) -> String {
        self.dir.join(name).display().to_string()
    }

    /// `FAKE_SENDMAIL`.
    fn fake_sendmail(&self) -> String {
        format!("{} -t", self.script("fake-sendmail.sh"))
    }

    /// `FAKE_FAILING_SENDMAIL`.
    fn fake_failing_sendmail(&self) -> String {
        format!("{} -t", self.script("fake-failing-sendmail.sh"))
    }

    /// `FAKE_INTERACTIVE_SENDMAIL`.
    fn fake_interactive_sendmail(&self) -> String {
        format!("{} -bs", self.script("fake-failing-sendmail.sh"))
    }

    /// The content of `$this->argsPath`.
    fn args(&self) -> String {
        fs::read_to_string(self.dir.join("sendmail_args")).unwrap()
    }
}

impl Drop for Fixtures {
    /// `tearDown()`.
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// `skipOnWindows()`.
fn skip_on_windows() -> bool {
    if cfg!(windows) {
        eprintln!("skipped: Windows does not support shebangs nor non-blocking standard streams");
    }
    cfg!(windows)
}

fn mail() -> SharedMessage {
    let mut mail = Email::new(None, None);
    mail.from(["from@mail.com"]).expect("from");
    mail.to(["to@mail.com"]).expect("to");
    mail.subject("Subject").expect("subject");
    mail.text(Some(Body::from("Some text")), "utf-8")
        .expect("text");
    SharedMessage::new(mail)
}

/// `defaultMailAndEnvelope()`.
fn default_mail_and_envelope() -> (SharedMessage, EnvelopeRef) {
    let mail = mail();
    let mut envelope = Envelope::create(&mail).unwrap();
    envelope
        .set_recipients(vec![Recipient::Address(address("recipient@mail.com"))])
        .unwrap();
    (mail, EnvelopeRef::new(envelope))
}

#[test]
fn testToString() {
    let t = SendmailTransport::new(None, None, None).unwrap();
    assert_eq!("smtp://sendmail", t.to_string());
}

#[test]
fn testToIsUsedWhenRecipientsAreNotSet() {
    if skip_on_windows() {
        return;
    }
    let fixtures = Fixtures::new();
    let mail = mail();
    let envelope = EnvelopeRef::new(Envelope::create(&mail).unwrap());

    let transport = SendmailTransport::new(Some(&fixtures.fake_sendmail()), None, None).unwrap();
    transport.send(&mail, Some(&envelope)).unwrap();

    assert_eq!(
        format!(
            "{} -ffrom@mail.com -- to@mail.com",
            fixtures.script("fake-sendmail.sh")
        ),
        fixtures.args()
    );
}

#[test]
fn testRecipientsAreUsedWhenSet() {
    if skip_on_windows() {
        return;
    }
    let fixtures = Fixtures::new();
    let (mail, envelope) = default_mail_and_envelope();

    let transport = SendmailTransport::new(Some(&fixtures.fake_sendmail()), None, None).unwrap();
    transport.send(&mail, Some(&envelope)).unwrap();

    assert_eq!(
        format!(
            "{} -ffrom@mail.com -- recipient@mail.com",
            fixtures.script("fake-sendmail.sh")
        ),
        fixtures.args()
    );
}

/// The exception of `$stream->terminate()` after the command `script`.
fn failure_of(script: &str, input: &[u8], with_temporary_file: bool) -> String {
    let mut stream = ProcessStream::new();
    stream.set_command(script);
    if !with_temporary_file {
        stream.set_without_temporary_file();
    }
    stream.initialize().expect("initialized");
    stream.write(input, true).expect("written");
    let error = stream.terminate().expect_err("the process fails");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    error.message().to_owned()
}

#[test]
fn testNonInteractiveProcessCanWriteOutputBeforeReadingTheMessage() {
    if skip_on_windows() {
        return;
    }
    let message = failure_of(
        "head -c 2097152 /dev/zero | tr '\\0' x; cat > /dev/null; printf 'end of diagnostics'; exit 42",
        &vec![b'a'; 2_097_152],
        true,
    );
    assert!(message.ends_with("end of diagnostics"));
}

#[test]
fn testLargeStandardErrorIsFullyCaptured() {
    if skip_on_windows() {
        return;
    }
    let message = failure_of(
        "cat > /dev/null; head -c 2097152 /dev/zero | tr '\\0' x >&2; printf 'end of diagnostics' >&2; exit 42",
        b"",
        true,
    );
    assert!(message.len() > 2_097_152);
    assert!(message.ends_with("end of diagnostics"));
}

#[test]
fn testStandardErrorIsCapturedWithoutTemporaryFile() {
    if skip_on_windows() {
        return;
    }
    assert_eq!(
        "Process failed with exit code 42: diagnostics",
        failure_of(
            "cat > /dev/null; printf diagnostics >&2; exit 42",
            b"",
            false
        )
    );
}

#[test]
fn testThrowsTransportExceptionOnFailure() {
    if skip_on_windows() {
        return;
    }
    let fixtures = Fixtures::new();
    let (mail, envelope) = default_mail_and_envelope();

    let transport =
        SendmailTransport::new(Some(&fixtures.fake_failing_sendmail()), None, None).unwrap();
    let error = transport.send(&mail, Some(&envelope)).unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(
        error
            .message()
            .contains("Process failed with exit code 42: Sending failed"),
        "{}",
        error.message()
    );
}

#[test]
fn testStreamIsClearedOnFailure() {
    if skip_on_windows() {
        return;
    }
    let fixtures = Fixtures::new();
    let (mail, envelope) = default_mail_and_envelope();

    let transport =
        SendmailTransport::new(Some(&fixtures.fake_failing_sendmail()), None, None).unwrap();
    let _ = transport.send(&mail, Some(&envelope));

    // the process resource of the stream (`ProcessStream::$stream`)
    assert!(!transport.with_stream(|stream| stream.is_running()));
}

/// The anonymous `SmtpTransport` that runs the stream's methods.
struct Interactive {
    transport: Arc<SmtpTransport>,
}

impl fmt::Display for Interactive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Interactive mode test")
    }
}

impl TransportInterface for Interactive {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.transport.with_stream(|stream| -> Result<()> {
            stream.initialize()?;
            stream.write(b"SMTP", true)?;
            stream.terminate()
        })?;
        let envelope = envelope.cloned().expect("an envelope");
        Ok(Some(SentMessage::new(message, envelope)?))
    }
}

#[test]
fn testDoesNotThrowWhenInteractive() {
    if skip_on_windows() {
        return;
    }
    let fixtures = Fixtures::new();
    let (mail, envelope) = default_mail_and_envelope();

    let mut transport =
        SendmailTransport::new(Some(&fixtures.fake_interactive_sendmail()), None, None).unwrap();
    // Replace the transport with an anonymous consumer that trigger the stream methods
    let inner = transport
        .smtp_transport()
        .expect("an SMTP transport")
        .clone();
    transport.set_transport(Arc::new(Interactive { transport: inner }));

    transport.send(&mail, Some(&envelope)).unwrap();

    assert_eq!(
        format!("{} -bs", fixtures.script("fake-failing-sendmail.sh")),
        fixtures.args()
    );
}

#[test]
fn testStopStopsTheInteractiveTransport() {
    let (mail, envelope) = default_mail_and_envelope();

    let stream = DummyStream::default();
    let sendmail_transport = interactive_sendmail(&stream);
    sendmail_transport.send(&mail, Some(&envelope)).unwrap();
    assert!(!stream.is_closed());

    sendmail_transport.stop().unwrap();
    assert!(stream.is_closed());

    sendmail_transport.send(&mail, Some(&envelope)).unwrap();
    assert!(!stream.is_closed());
}

#[test]
fn testRateLimiterAppliesToTheInteractiveTransport() {
    let (mail, envelope) = default_mail_and_envelope();

    let sendmail_transport = interactive_sendmail(&DummyStream::default());
    let config = php_array![
        "id" => "sendmail",
        "policy" => "fixed_window",
        "limit" => 1i64,
        "interval" => "1 hour",
    ];
    let factory =
        RateLimiterFactory::new(&config, Arc::new(InMemoryStorage::new())).expect("a factory");
    sendmail_transport.set_rate_limiter_factory(Arc::new(factory));
    sendmail_transport.send(&mail, Some(&envelope)).unwrap();

    let error = sendmail_transport
        .send(&mail, Some(&envelope))
        .expect_err("over the limit");
    assert!(error.is_a("Symfony\\Component\\RateLimiter\\Exception\\RateLimitExceededException"));
}
