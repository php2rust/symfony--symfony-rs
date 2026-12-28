//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\MessageGroupAwareInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! A message is a PHP object (a php-value `Object`): a message class that
//! implements the interface answers `instance_of()` for
//! [`MessageGroupAwareInterface::CLASS`] and `getMessageGroupId` through
//! `call_method()`, which is how `AddFifoStampMiddleware` reads it.
//!
//! Upstream: symfony/amazon-sqs-messenger MessageGroupAwareInterface.php

use php2rs_compatibility_tools::value::{Object, Value, ops};

/// A message that names its FIFO message group.
pub trait MessageGroupAwareInterface {
    /// The interface name.
    const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\MessageGroupAwareInterface";

    /// The max length of `MessageGroupId` is 128 characters.
    /// Valid values: alphanumeric characters and punctuation
    /// (``!"#$%&'()*+,-./:;<=>?@[]^_`{|}~``).
    fn get_message_group_id(&self) -> Option<String>;
}

/// The interface name.
pub const MESSAGE_GROUP_AWARE_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\MessageGroupAwareInterface";

/// `$message->getMessageGroupId()` of a message that implements the
/// interface; `None` for any other message.
#[must_use]
pub fn message_group_id(message: &Object) -> Option<String> {
    if !message.instance_of(MESSAGE_GROUP_AWARE_INTERFACE) {
        return None;
    }
    match message.call_method("getMessageGroupId", &[]) {
        Some(Ok(Value::Null) | Err(_)) | None => None,
        Some(Ok(value)) => ops::to_string(&value)
            .ok()
            .map(|id| id.to_string_lossy().into_owned()),
    }
}
