//! Port of Symfony\Component\Notifier\Bridge\MessageMedia\MessageMediaOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/message-media-notifier MessageMediaOptions.php

use php2rs_compatibility_tools::value::PhpArray;

symfony_notifier::array_options! {
    /// `final class MessageMediaOptions implements MessageOptionsInterface`.
    pub struct MessageMediaOptions = "Symfony\\Component\\Notifier\\Bridge\\MessageMedia\\MessageMediaOptions";
    recipient_id: |_options| None;
    /// `callbackUrl($callbackUrl)`.
    callback_url("callback_url": &str);
    /// `deliveryReport($deliveryReport)`.
    delivery_report("delivery_report": bool);
    /// `format($format)`.
    format("format": &str);
    /// `media($media)`.
    media("media": PhpArray);
    /// `expiry($expiry)`.
    expiry("message_expiry_timestamp": i64);
    /// `metadata($metadata)`.
    metadata("metadata": PhpArray);
    /// `scheduled($scheduled)`.
    scheduled("scheduled": &str);
    /// `subject($subject)`.
    subject("subject": &str);
}
