//! `send()` of a mailer called with PHP values, checked against
//! `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). Each case here makes the same calls as the recorder's
//! case of the same name.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_mailer::objects::send;
use php2rs_rustfony_mailer::transport::{AbstractTransport, TransportInterface};
use php2rs_rustfony_mailer::{EnvelopeRef, Mailer, Result, SentMessage, SharedMessage};
use rstest::rstest;
use symfony_mime::Address;
use symfony_mime::objects::EmailObject;

fn recorded(name: &str) -> Outcome {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    outcome(&case["outcome"]).unwrap()
}

/// The result of a call, as the recorder writes it.
fn told(result: std::result::Result<Value, Thrown>) -> Outcome {
    match result {
        Ok(value) => Outcome::Value(value),
        Err(thrown) => Outcome::Throws {
            class: thrown.class,
            message: thrown.message.to_string(),
        },
    }
}

/// `KeptMails` of the recorder: keeps the messages in the place of sending
/// them.
#[derive(Debug, Default)]
struct KeptMails {
    parent: AbstractTransport,
    mails: Mutex<Vec<Value>>,
}

impl fmt::Display for KeptMails {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("kept://")
    }
}

/// The message with the same date and id at each run.
fn same_text(message: &[u8]) -> Value {
    let message = String::from_utf8(message.to_vec()).unwrap();
    let line = |line: &str| match line.split_once(": ") {
        Some((name @ ("Date" | "Message-ID"), _)) => format!("{name}: x"),
        _ => line.to_owned(),
    };
    let lines: Vec<_> = message.split("\r\n").map(line).collect();
    lines.join("\r\n").into()
}

fn text(address: &Address) -> Value {
    Value::String(PhpString::from(address.get_address()))
}

impl TransportInterface for KeptMails {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.parent.send("kept://", message, envelope, |sent| {
            let envelope = sent.get_envelope().lock();
            let recipients = envelope.get_recipients();
            let recipients = recipients.iter().map(text);
            let mail = php_array![
                text(&envelope.get_sender()?),
                Value::Array(PhpArray::list(recipients)),
                same_text(&sent.to_string()?),
            ];
            let mut mails = self.mails.lock().unwrap_or_else(PoisonError::into_inner);
            mails.push(mail.into());
            Ok(())
        })
    }
}

/// `new Email()` after the calls.
fn email(calls: &[(&str, &str)]) -> Value {
    let email = EmailObject::construct();
    for (method, argument) in calls {
        let object = email.as_object().unwrap();
        let answer = object.call_method(method, &[(*argument).into()]);
        answer.unwrap().unwrap();
    }
    email
}

const ORDER: [(&str, &str); 4] = [
    ("from", "shop@example.com"),
    ("to", "ada@example.com"),
    ("subject", "Order"),
    ("text", "Hello"),
];

#[rstest]
#[case::as_in_php("send", &[ORDER.as_slice(), &[("addBcc", "bob@example.com")]].concat())]
#[case::without_a_sender(
    "send_without_a_sender",
    &[("to", "ada@example.com"), ("text", "Hello")]
)]
#[case::without_a_recipient(
    "send_without_a_recipient",
    &[("from", "shop@example.com"), ("text", "Hello")]
)]
#[case::without_a_body(
    "send_without_a_body",
    &[("from", "shop@example.com"), ("to", "ada@example.com")]
)]
fn an_email_is_sent(#[case] name: &str, #[case] calls: &[(&str, &str)]) {
    let transport = Arc::new(KeptMails::default());
    let mailer = Mailer::new(transport.clone());

    let sent = send(&mailer, &[email(calls)]);

    let mails = PhpArray::list(transport.mails.lock().unwrap().iter().cloned());
    assert_eq!(told(sent.map(|_| Value::Array(mails))), recorded(name));
}

#[rstest]
fn send_gives_nothing() {
    let mailer = Mailer::new(Arc::new(KeptMails::default()));

    let answer = send(&mailer, &[email(&ORDER)]);

    assert_eq!(told(answer), recorded("send_gives_nothing"));
}

/// Rust only: an application has no envelope object to give.
#[rstest]
#[case::no_message(&["text".into()])]
#[case::an_envelope(&[email(&ORDER), "envelope".into()])]
fn another_argument_is_refused(#[case] arguments: &[Value]) {
    let mailer = Mailer::new(Arc::new(KeptMails::default()));

    let error = send(&mailer, arguments).unwrap_err();

    assert_eq!(error.class, "TypeError");
}
