//! What the DKIM and S/MIME listener tests share.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::{Envelope, EnvelopeRef, SharedMessage};
use symfony_mime::Message;
use symfony_mime::crypto::{PgpOptions, PgpSigner};
use symfony_mime::header::{Header, Headers, MailboxListHeader, UnstructuredHeader};
use symfony_mime::part::{Part, TextPart};

use crate::support::{RecordingLogger, address};

/// `\dirname(__DIR__).'/Fixtures/'.$name`.
pub fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// `new Message(new Headers(new MailboxListHeader('From',
/// [new Address('sender@example.com')]), ...), new TextPart('hello'))`.
pub fn message(encrypt: bool) -> SharedMessage {
    let names: &[(&str, &str)] = if encrypt {
        &[("X-SMime-Encrypt", "true")]
    } else {
        &[]
    };
    message_with("sender@example.com", names)
}

/// The same message from `$from`, with the text headers `$names`.
pub fn message_with(from: &str, names: &[(&str, &str)]) -> SharedMessage {
    let mut headers = Headers::default();
    headers
        .add(Header::MailboxList(
            MailboxListHeader::new("From", vec![address(from)]).expect("header"),
        ))
        .expect("header");
    for (name, value) in names {
        headers
            .add(Header::Unstructured(
                UnstructuredHeader::new(name, value).expect("header"),
            ))
            .expect("header");
    }
    let body = TextPart::new("hello", None, "plain", None).expect("text part");
    SharedMessage::from(Message::new(Some(headers), Some(Part::Text(body))))
}

/// The class of the body of a message.
pub fn body_class(message: &SharedMessage) -> &'static str {
    match &*message.lock() {
        symfony_mime::AnyMessage::Message(message) => {
            message.get_body().map_or("null", Part::class)
        }
        _ => "not a Message",
    }
}

/// `new Envelope(new Address($sender), [...])`.
pub fn envelope_to(sender: &str, recipients: &[&str]) -> EnvelopeRef {
    EnvelopeRef::new(
        Envelope::new(
            address(sender),
            recipients.iter().map(|email| address(email)).collect(),
        )
        .expect("envelope"),
    )
}

/// The addresses of the event's envelope.
pub fn recipients(event: &MessageEvent) -> Vec<String> {
    event
        .get_envelope()
        .lock()
        .get_recipients()
        .iter()
        .map(|address| String::from_utf8_lossy(address.get_address()).into_owned())
        .collect()
}

/// `$message->getHeaders()->has($name)`.
pub fn has_header(message: &SharedMessage, name: &str) -> bool {
    message
        .with_headers(|headers| headers.has(name))
        .expect("a Message")
}

/// The path of a PGP key of the tests: symfony/mime has the same keys as
/// `Tests/Fixtures/pgp_{public,secret}_key.asc`.
pub fn pgp_key(name: &str) -> String {
    format!(
        "{}/../mime/tests/fixtures/pgp_test_{name}_key.asc",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// `setUp()`: without `gpg` the test is skipped.
pub fn skipped_without_gpg() -> bool {
    let missing = std::process::Command::new("gpg")
        .arg("--version")
        .output()
        .is_err();
    if missing {
        eprintln!("skipped: The \"gpg\" binary is not available.");
    }
    missing
}

/// The one warning of `logger`: its message and context.
pub fn warning(logger: &RecordingLogger) -> (String, psr_log::Context) {
    let mut records = logger.records();
    assert_eq!(1, records.len());
    let (level, message, context) = records.remove(0);
    assert_eq!(psr_log::LogLevel::Warning, level);
    (message, context)
}

/// The context `['recipients' => [$recipient], $option => $value]`.
pub fn missing_context(recipient: &str, option: &str, value: &str) -> psr_log::Context {
    vec![
        (
            "recipients".to_owned(),
            psr_log::ContextValue::Value(Value::Array(PhpArray::list([Value::from(recipient)]))),
        ),
        (option.to_owned(), psr_log::ContextValue::from(value)),
    ]
}

/// The `PgpSigner` with the keys of the tests.
pub fn pgp_signer() -> PgpSigner {
    PgpSigner::new(
        &pgp_key("secret"),
        Some(&pgp_key("public")),
        Some("test1234"),
        PgpOptions::default(),
    )
}
