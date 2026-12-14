//! What the DKIM and S/MIME listener tests share.
//!
//! Upstream: none

use symfony_mailer::SharedMessage;
use symfony_mime::Message;
use symfony_mime::header::{Header, Headers, MailboxListHeader, UnstructuredHeader};
use symfony_mime::part::{Part, TextPart};

use crate::support::address;

/// `\dirname(__DIR__).'/Fixtures/'.$name`.
pub fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// `new Message(new Headers(new MailboxListHeader('From',
/// [new Address('sender@example.com')]), ...), new TextPart('hello'))`.
pub fn message(encrypt: bool) -> SharedMessage {
    let mut headers = Headers::default();
    headers
        .add(Header::MailboxList(
            MailboxListHeader::new("From", vec![address("sender@example.com")]).expect("header"),
        ))
        .expect("header");
    if encrypt {
        headers
            .add(Header::Unstructured(
                UnstructuredHeader::new("X-SMime-Encrypt", "true").expect("header"),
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
