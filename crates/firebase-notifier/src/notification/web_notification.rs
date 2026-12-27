//! Port of Symfony\Component\Notifier\Bridge\Firebase\Notification\WebNotification.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier Notification/WebNotification.php

use crate::firebase_options::firebase_notification;

firebase_notification! {
    /// `final class WebNotification extends FirebaseOptions`: deprecated since
    /// Symfony 8.2, use [`FirebaseOptions`](crate::FirebaseOptions).
    pub struct WebNotification = "Symfony\\Component\\Notifier\\Bridge\\Firebase\\Notification\\WebNotification";
    /// `icon($icon)`.
    icon(add_webpush_option, "icon": &str);
    /// `clickAction($clickAction)`.
    click_action(add_webpush_option, "click_action": &str);
}
