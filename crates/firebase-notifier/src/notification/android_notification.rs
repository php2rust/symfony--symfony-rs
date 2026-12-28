//! Port of Symfony\Component\Notifier\Bridge\Firebase\Notification\AndroidNotification.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier Notification/AndroidNotification.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::firebase_options::firebase_notification;

firebase_notification! {
    /// `final class AndroidNotification extends FirebaseOptions`: deprecated since
    /// Symfony 8.2, use [`FirebaseOptions`](crate::FirebaseOptions).
    pub struct AndroidNotification = "Symfony\\Component\\Notifier\\Bridge\\Firebase\\Notification\\AndroidNotification";
    /// `channelId($channelId)`.
    channel_id(add_android_option, "channel_id": &str);
    /// `icon($icon)`.
    icon(add_android_option, "icon": &str);
    /// `sound($sound)`.
    sound(add_android_option, "sound": &str);
    /// `tag($tag)`.
    tag(add_android_option, "tag": &str);
    /// `color($color)`.
    color(add_android_option, "color": &str);
    /// `clickAction($clickAction)`.
    click_action(add_android_option, "click_action": &str);
    /// `bodyLocKey($bodyLocKey)`.
    body_loc_key(add_android_option, "body_loc_key": &str);
    /// `bodyLocArgs($bodyLocArgs)`.
    body_loc_args(add_android_option, "body_loc_args": PhpArray);
    /// `titleLocKey($titleLocKey)`.
    title_loc_key(add_android_option, "title_loc_key": &str);
    /// `titleLocArgs($titleLocArgs)`.
    title_loc_args(add_android_option, "title_loc_args": PhpArray);
}
