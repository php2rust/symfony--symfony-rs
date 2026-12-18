//! Port of Symfony\Component\Notifier\Bridge\ClickSend\ClickSendOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/click-send-notifier ClickSendOptions.php

symfony_notifier::array_options! {
    /// `final class ClickSendOptions implements MessageOptionsInterface`.
    pub struct ClickSendOptions = "Symfony\\Component\\Notifier\\Bridge\\ClickSend\\ClickSendOptions";
    recipient_id: |_options| None;
    /// `country($country)`.
    country("country": &str);
    /// `customString($customString)`.
    custom_string("custom_string": &str);
    /// `fromEmail($fromEmail)`.
    from_email("from_email": &str);
    /// `listId($listId)`.
    list_id("list_id": &str);
    /// `schedule($schedule)`.
    schedule("schedule": i64);
    /// `source($source)`.
    source("source": &str);
}
