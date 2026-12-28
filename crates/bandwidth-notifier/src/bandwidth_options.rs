//! Port of Symfony\Component\Notifier\Bridge\Bandwidth\BandwidthOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/bandwidth-notifier BandwidthOptions.php

use php2rs_compatibility_tools::value::PhpArray;

symfony_notifier::array_options! {
    /// `final class BandwidthOptions implements MessageOptionsInterface`.
    pub struct BandwidthOptions = "Symfony\\Component\\Notifier\\Bridge\\Bandwidth\\BandwidthOptions";
    recipient_id: |_options| None;
    /// `accountId($accountId)`.
    account_id("accountId": &str);
    /// `applicationId($applicationId)`.
    application_id("applicationId": &str);
    /// `expiration($expiration)`.
    expiration("expiration": &str);
    /// `media($media)`.
    media("media": PhpArray);
    /// `priority($priority)`.
    priority("priority": &str);
    /// `tag($tag)`.
    tag("tag": &str);
}
