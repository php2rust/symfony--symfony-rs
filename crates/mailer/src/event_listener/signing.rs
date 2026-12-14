//! What the DKIM and S/MIME listeners share: the message they sign or
//! encrypt, as the mime signers take it.
//!
//! Upstream: none

use symfony_mime::AnyMessage;
use symfony_mime::crypto::MessageRef;

/// `$message instanceof Message`: the message as the signers take it, or
/// `None` for a `RawMessage`.
pub(crate) fn message_ref(message: &AnyMessage) -> Option<MessageRef<'_>> {
    match message {
        AnyMessage::Message(message) => Some(MessageRef::from(&**message)),
        AnyMessage::Email(email) => Some(MessageRef::from(&**email)),
        AnyMessage::Raw(_) => None,
    }
}
