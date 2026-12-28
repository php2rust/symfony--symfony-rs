//! Port of Symfony\Component\Notifier\Bridge\Engagespot\EngagespotOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/engagespot-notifier EngagespotOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::transport::http_support::{at, text};

symfony_notifier::array_options! {
    /// `final class EngagespotOptions implements MessageOptionsInterface`.
    pub struct EngagespotOptions = "Symfony\\Component\\Notifier\\Bridge\\Engagespot\\EngagespotOptions";
    recipient_id: |options| match at(options, "to") {
        Value::Null => None,
        to => Some(text(to)),
    };
    /// `campaignName($campaignName)`.
    campaign_name("campaign_name": &str);
    /// `to($to)`.
    to("to": &str);
    /// `identifiers($identifiers)`.
    identifiers("identifiers": PhpArray);
    /// `everyone($everyone)`.
    everyone("everyone": bool);
    /// `icon($icon)`.
    icon("icon": &str);
    /// `url($url)`.
    url("url": &str);
}
