//! What the DKIM, S/MIME and PGP listeners share: the message they sign or
//! encrypt, as the mime signers take it.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::ContextValue;
use symfony_mime::crypto::MessageRef;
use symfony_mime::header::HeaderBody;
use symfony_mime::{Address, AnyMessage};

use crate::envelope::Recipient;
use crate::event::MessageEvent;
use crate::exception::Result;
use crate::shared::headers_mut;

/// `$message instanceof Message`: the message as the signers take it, or
/// `None` for a `RawMessage`.
pub(crate) fn message_ref(message: &AnyMessage) -> Option<MessageRef<'_>> {
    match message {
        AnyMessage::Message(message) => Some(MessageRef::from(&**message)),
        AnyMessage::Email(email) => Some(MessageRef::from(&**email)),
        AnyMessage::Raw(_) => None,
    }
}

/// Removes the header `name` of a `Message`: whether it had it.
pub(crate) fn remove_header(message: &mut AnyMessage, name: &str) -> bool {
    match headers_mut(message) {
        Some(headers) if headers.has(name) => {
            headers.remove(name);
            true
        }
        _ => false,
    }
}

/// The text of the event message's header `name`; `None` for a
/// `RawMessage` or without the header.
pub(crate) fn encryption_header(event: &MessageEvent, name: &str) -> Option<String> {
    event
        .get_message()
        .with_headers(|headers| {
            headers.get_header_body(name).map(|body| match body {
                HeaderBody::Text(text) => String::from_utf8_lossy(&text).into_owned(),
                _ => String::new(),
            })
        })
        .flatten()
}

/// `$address->getAddress()`.
pub(crate) fn email_of(address: &Address) -> String {
    String::from_utf8_lossy(address.get_address()).into_owned()
}

/// `'"'.implode('", "', $emails).'"'`.
pub(crate) fn quoted(emails: &[String]) -> String {
    format!("\"{}\"", emails.join("\", \""))
}

/// The log context of the recipients without a key.
pub(crate) fn missing_context(
    missing: &[String],
    option: &str,
    value: &str,
) -> Vec<(String, ContextValue)> {
    let recipients = PhpArray::list(missing.iter().map(|email| Value::from(email.as_str())));
    vec![
        (
            "recipients".to_owned(),
            ContextValue::Value(Value::Array(recipients)),
        ),
        (option.to_owned(), ContextValue::from(value)),
    ]
}

/// The recipients of an envelope, by the file (a key, a certificate) that
/// a message is encrypted with for them.
pub(crate) struct Recipients {
    /// The envelope's recipients.
    pub(crate) all: Vec<Address>,
    /// The file by address, in the order of the recipients.
    pub(crate) paths: Vec<(String, String)>,
    /// The addresses without a file.
    pub(crate) missing: Vec<String>,
}

impl Recipients {
    /// Asks `find` for the file of each recipient of the event's envelope.
    pub(crate) fn find(
        event: &MessageEvent,
        find: impl Fn(&str) -> Result<Option<String>>,
    ) -> Result<Self> {
        let all = event.get_envelope().lock().get_recipients();
        let emails: Vec<String> = all.iter().map(email_of).collect();
        let mut recipients = Self {
            all,
            paths: Vec::new(),
            missing: Vec::new(),
        };
        for email in emails {
            match find(&email)? {
                Some(path) => recipients.set_path(email, path),
                None => recipients.missing.push(email),
            }
        }
        Ok(recipients)
    }

    /// `$paths[$email] = $path`.
    pub(crate) fn set_path(&mut self, email: String, path: String) {
        match self.paths.iter_mut().find(|(known, _)| *known == email) {
            Some(entry) => entry.1 = path,
            None => self.paths.push((email, path)),
        }
    }

    /// Takes the recipients without a file out of the envelope; `false`,
    /// and no change, when no recipient stays.
    pub(crate) fn drop_missing(&mut self, event: &MessageEvent) -> Result<bool> {
        let kept: Vec<Address> = self
            .all
            .iter()
            .filter(|address| !self.missing.contains(&email_of(address)))
            .cloned()
            .collect();
        if kept.is_empty() {
            return Ok(false);
        }
        event
            .get_envelope()
            .lock()
            .set_recipients(kept.iter().cloned().map(Recipient::from).collect())?;
        self.all = kept;
        Ok(true)
    }
}
