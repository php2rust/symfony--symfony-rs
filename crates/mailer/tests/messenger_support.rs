//! Helpers of the tests that use the message bus (feature `messenger`).
//!
//! Upstream: none

use php2rs_rustfony_mailer::SharedMessage;
use symfony_mime::header::HeaderBody;
use symfony_mime::part::Body;
use symfony_mime::{AnyMessage, Email};

/// `(new Email())->from($from)->to($to)->subject($subject)->text($text)`.
pub fn email_with_subject(subject: &str) -> SharedMessage {
    let mut email = Email::new(None, None);
    email.from(["sender@example.com"]).expect("from");
    email.to(["recipient@example.com"]).expect("to");
    email.subject(subject).expect("subject");
    email
        .text(Some(Body::from("Hello")), "utf-8")
        .expect("text");
    SharedMessage::from(email)
}

/// `$message->getSubject()`.
pub fn subject_of(message: &SharedMessage) -> String {
    match &*message.lock() {
        AnyMessage::Email(email) => {
            String::from_utf8_lossy(&email.get_subject().unwrap_or_default()).into_owned()
        }
        _ => String::new(),
    }
}

/// `$message->getHeaders()->get($name)->getBody()` of a text header.
pub fn text_header(message: &SharedMessage, name: &str) -> Option<String> {
    match message
        .with_headers(|headers| headers.get_header_body(name))
        .flatten()
    {
        Some(HeaderBody::Text(text)) => Some(String::from_utf8_lossy(&text).into_owned()),
        _ => None,
    }
}
