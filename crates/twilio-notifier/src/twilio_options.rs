//! Port of Symfony\Component\Notifier\Bridge\Twilio\TwilioOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twilio-notifier TwilioOptions.php

symfony_notifier::array_options! {
    /// `final class TwilioOptions implements MessageOptionsInterface`.
    pub struct TwilioOptions = "Symfony\\Component\\Notifier\\Bridge\\Twilio\\TwilioOptions";
    recipient_id: |_options| None;
    /// `webhookUrl($url)`: the `StatusCallback` of the message.
    webhook_url("webhook_url": &str);
}
