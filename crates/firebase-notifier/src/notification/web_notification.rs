//! Port of Symfony\Component\Notifier\Bridge\Firebase\Notification\WebNotification.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier Notification/WebNotification.php

use crate::firebase_options::firebase_options;

firebase_options! {
    /// `final class WebNotification extends FirebaseOptions`.
    pub struct WebNotification = "Symfony\\Component\\Notifier\\Bridge\\Firebase\\Notification\\WebNotification";
    /// `icon($icon)`.
    icon("icon": &str);
    /// `clickAction($clickAction)`.
    click_action("click_action": &str);
}
