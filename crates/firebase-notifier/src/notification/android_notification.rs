//! Port of Symfony\Component\Notifier\Bridge\Firebase\Notification\AndroidNotification.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier Notification/AndroidNotification.php

use php_value::PhpArray;

use crate::firebase_options::firebase_options;

firebase_options! {
    /// `final class AndroidNotification extends FirebaseOptions`.
    pub struct AndroidNotification = "Symfony\\Component\\Notifier\\Bridge\\Firebase\\Notification\\AndroidNotification";
    /// `channelId($channelId)`.
    channel_id("android_channel_id": &str);
    /// `icon($icon)`.
    icon("icon": &str);
    /// `sound($sound)`.
    sound("sound": &str);
    /// `tag($tag)`.
    tag("tag": &str);
    /// `color($color)`.
    color("color": &str);
    /// `clickAction($clickAction)`.
    click_action("click_action": &str);
    /// `bodyLocKey($bodyLocKey)`.
    body_loc_key("body_loc_key": &str);
    /// `bodyLocArgs($bodyLocArgs)`.
    body_loc_args("body_loc_args": PhpArray);
    /// `titleLocKey($titleLocKey)`.
    title_loc_key("title_loc_key": &str);
    /// `titleLocArgs($titleLocArgs)`.
    title_loc_args("title_loc_args": PhpArray);
}
