//! Port of Symfony\Component\Notifier\Bridge\Firebase\Notification\IOSNotification.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier Notification/IOSNotification.php

use php_value::PhpArray;

use crate::firebase_options::firebase_options;

firebase_options! {
    /// `final class IOSNotification extends FirebaseOptions`.
    pub struct IOSNotification = "Symfony\\Component\\Notifier\\Bridge\\Firebase\\Notification\\IOSNotification";
    /// `sound($sound)`.
    sound("sound": &str);
    /// `badge($badge)`.
    badge("badge": &str);
    /// `clickAction($clickAction)`.
    click_action("click_action": &str);
    /// `subtitle($subtitle)`.
    subtitle("subtitle": &str);
    /// `bodyLocKey($bodyLocKey)`.
    body_loc_key("body_loc_key": &str);
    /// `bodyLocArgs($bodyLocArgs)`.
    body_loc_args("body_loc_args": PhpArray);
    /// `titleLocKey($titleLocKey)`.
    title_loc_key("title_loc_key": &str);
    /// `titleLocArgs($titleLocArgs)`.
    title_loc_args("title_loc_args": PhpArray);
}
