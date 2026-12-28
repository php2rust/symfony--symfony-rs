//! Port of Symfony\Component\Notifier\Bridge\MessageBird\MessageBirdOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/message-bird-notifier MessageBirdOptions.php

use php2rs_compatibility_tools::value::PhpArray;

symfony_notifier::array_options! {
    /// `final class MessageBirdOptions implements MessageOptionsInterface`.
    pub struct MessageBirdOptions = "Symfony\\Component\\Notifier\\Bridge\\MessageBird\\MessageBirdOptions";
    recipient_id: |_options| None;
    /// `createdDatetime($createdDatetime)`.
    created_datetime("createdDatetime": &str);
    /// `dataCoding($dataCoding)`.
    data_coding("dataCoding": &str);
    /// `gateway($gateway)`.
    gateway("gateway": i64);
    /// `groupIds($groupIds)`.
    group_ids("groupIds": PhpArray);
    /// `mClass($mClass)`.
    m_class("mClass": i64);
    /// `reference($reference)`.
    reference("reference": &str);
    /// `reportUrl($reportUrl)`.
    report_url("reportUrl": &str);
    /// `scheduledDatetime($scheduledDatetime)`.
    scheduled_datetime("scheduledDatetime": &str);
    /// `shortenUrls($shortenUrls)`.
    shorten_urls("shortenUrls": bool);
    /// `type($type)`.
    r#type("type": &str);
    /// `typeDetails($typeDetails)`.
    type_details("typeDetails": &str);
    /// `validity($validity)`.
    validity("validity": i64);
}
