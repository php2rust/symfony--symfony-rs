//! Port of Symfony\Component\Notifier\Bridge\Firebase\Notification\IOSNotification.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier Notification/IOSNotification.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::firebase_options::firebase_notification;

firebase_notification! {
    /// `final class IOSNotification extends FirebaseOptions`: deprecated since
    /// Symfony 8.2, use [`FirebaseOptions`](crate::FirebaseOptions).
    pub struct IOSNotification = "Symfony\\Component\\Notifier\\Bridge\\Firebase\\Notification\\IOSNotification";
    /// `sound($sound)`.
    sound(add_apns_option, "sound": &str);
    /// `badge($badge)`.
    badge(add_apns_option, "badge": &str);
    /// `clickAction($clickAction)`.
    click_action(add_apns_option, "category": &str);
    /// `subtitle($subtitle)`.
    subtitle(add_apns_alert_option, "subtitle": &str);
    /// `bodyLocKey($bodyLocKey)`.
    body_loc_key(add_apns_alert_option, "body_loc_key": &str);
    /// `bodyLocArgs($bodyLocArgs)`.
    body_loc_args(add_apns_alert_option, "body_loc_args": PhpArray);
    /// `titleLocKey($titleLocKey)`.
    title_loc_key(add_apns_alert_option, "title_loc_key": &str);
    /// `titleLocArgs($titleLocArgs)`.
    title_loc_args(add_apns_alert_option, "title_loc_args": PhpArray);
}
