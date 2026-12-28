//! Port of Symfony\Component\Notifier\Bridge\Prelude\PreludeOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/prelude-notifier PreludeOptions.php

use php2rs_compatibility_tools::value::PhpArray;

symfony_notifier::array_options! {
    /// `final class PreludeOptions implements MessageOptionsInterface`.
    pub struct PreludeOptions = "Symfony\\Component\\Notifier\\Bridge\\Prelude\\PreludeOptions";
    recipient_id: |_options| None;
    /// `templateId($templateId)`.
    template_id("template_id": &str);
    /// `variables($variables)`.
    variables("variables": PhpArray);
    /// `from($from)`.
    from("from": &str);
    /// `locale($locale)`.
    locale("locale": &str);
    /// `expiresAt($expiresAt)`.
    expires_at("expires_at": &str);
    /// `scheduleAt($scheduleAt)`.
    schedule_at("schedule_at": &str);
    /// `callbackUrl($callbackUrl)`.
    callback_url("callback_url": &str);
    /// `correlationId($correlationId)`.
    correlation_id("correlation_id": &str);
    /// `preferredChannel($preferredChannel)`.
    preferred_channel("preferred_channel": &str);
}
