//! Port of Symfony\Component\Notifier\Bridge\GatewayApi\GatewayApiOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/gateway-api-notifier GatewayApiOptions.php

symfony_notifier::array_options! {
    /// `final class GatewayApiOptions implements MessageOptionsInterface`.
    pub struct GatewayApiOptions = "Symfony\\Component\\Notifier\\Bridge\\GatewayApi\\GatewayApiOptions";
    recipient_id: |_options| None;
    /// `class($class)`.
    class("class": &str);
    /// `userRef($userRef)`.
    user_ref("userref": &str);
    /// `callbackUrl($callbackUrl)`.
    callback_url("callback_url": &str);
    /// `label($label)`.
    label("label": &str);
}
