//! Port of Symfony\Component\Notifier\Bridge\Firebase\FirebaseOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier FirebaseOptions.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::transport::http_support::at;

use crate::TargetType;
use crate::notification::{AndroidNotification, IOSNotification, WebNotification};

/// `class FirebaseOptions implements MessageOptionsInterface`.
///
/// See <https://firebase.google.com/docs/reference/fcm/rest/v1/projects.messages>.
#[derive(Debug, Clone)]
pub struct FirebaseOptions {
    target: String,
    options: PhpArray,
    target_type: TargetType,
}

/// `$options[$path[0]][$path[1]]... [$key] = $value`; an array that is
/// missing or `null` (`??= []`) is made.
fn set_in(options: &mut PhpArray, path: &[&str], key: &str, value: Value) {
    let Some((first, rest)) = path.split_first() else {
        options.insert(key, value);
        return;
    };
    let mut nested = match options.get(&Key::from(*first)) {
        Some(Value::Array(nested)) => nested.clone(),
        _ => PhpArray::new(),
    };
    set_in(&mut nested, rest, key, value);
    options.insert(*first, Value::Array(nested));
}

impl FirebaseOptions {
    /// `FirebaseOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Firebase\\FirebaseOptions";

    /// `new FirebaseOptions($target, $options, $data)`: a topic target. The
    /// keys and the values of `$data` are strings; an empty `$data` keeps
    /// the one of `$options`.
    #[must_use]
    pub fn new(target: &str, mut options: PhpArray, data: PhpArray) -> Self {
        if !data.is_empty() {
            options.insert("data", Value::Array(data));
        } else if at(&options, "data").is_null() {
            options.insert("data", Value::Array(PhpArray::new()));
        }

        Self {
            target: target.to_owned(),
            options,
            target_type: TargetType::Topic,
        }
    }

    /// The `$targetType` argument of the constructor.
    #[must_use]
    pub const fn with_target_type(mut self, target_type: TargetType) -> Self {
        self.target_type = target_type;
        self
    }

    /// `title($title)`.
    #[must_use]
    pub fn title(self, title: &str) -> Self {
        self.add_notification_option("title", Value::from(title))
    }

    /// `body($body)`.
    #[must_use]
    pub fn body(self, body: &str) -> Self {
        self.add_notification_option("body", Value::from(body))
    }

    /// `image($image)`: the URL of an image that the device downloads and
    /// shows in the notification.
    #[must_use]
    pub fn image(self, image: &str) -> Self {
        self.add_notification_option("image", Value::from(image))
    }

    /// `data($data)`.
    #[must_use]
    pub fn data(self, data: PhpArray) -> Self {
        self.set("data", data)
    }

    /// `notification($notification)`.
    #[must_use]
    pub fn notification(self, notification: PhpArray) -> Self {
        self.set("notification", notification)
    }

    /// `android($android)`.
    #[must_use]
    pub fn android(self, android: PhpArray) -> Self {
        self.set("android", android)
    }

    /// `webpush($webpush)`.
    #[must_use]
    pub fn webpush(self, webpush: PhpArray) -> Self {
        self.set("webpush", webpush)
    }

    /// `apns($apns)`.
    #[must_use]
    pub fn apns(self, apns: PhpArray) -> Self {
        self.set("apns", apns)
    }

    /// `fcmOptions($fcmOptions)`.
    #[must_use]
    pub fn fcm_options(self, fcm_options: PhpArray) -> Self {
        self.set("fcm_options", fcm_options)
    }

    /// `addNotificationOption($key, $value)`.
    #[must_use]
    pub fn add_notification_option(self, key: &str, value: Value) -> Self {
        self.add(&["notification"], key, value)
    }

    /// `addAndroidOption($key, $value)`.
    #[must_use]
    pub fn add_android_option(self, key: &str, value: Value) -> Self {
        self.add(&["android", "notification"], key, value)
    }

    /// `addWebpushOption($key, $value)`.
    #[must_use]
    pub fn add_webpush_option(self, key: &str, value: Value) -> Self {
        self.add(&["webpush", "notification"], key, value)
    }

    /// `addApnsOption($key, $value)`.
    #[must_use]
    pub fn add_apns_option(self, key: &str, value: Value) -> Self {
        self.add(&["apns", "payload", "aps"], key, value)
    }

    /// `addApnsAlertOption($key, $value)`.
    #[must_use]
    pub fn add_apns_alert_option(self, key: &str, value: Value) -> Self {
        self.add(&["apns", "payload", "aps", "alert"], key, value)
    }

    fn add(mut self, path: &[&str], key: &str, value: Value) -> Self {
        set_in(&mut self.options, path, key, value);
        self
    }

    fn set(mut self, key: &str, value: PhpArray) -> Self {
        self.options.insert(key, Value::Array(value));
        self
    }
}

impl MessageOptionsInterface for FirebaseOptions {
    fn to_array(&self) -> PhpArray {
        let mut options = self.options.clone();
        options.insert(self.target_type.value(), Value::from(self.target.as_str()));
        options
    }

    fn recipient_id(&self) -> Option<String> {
        Some(format!("[{}]{}", self.target_type.value(), self.target))
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}

/// Declares a deprecated subclass of `FirebaseOptions`: the constructor,
/// the methods of the parent and the class's own setters.
macro_rules! firebase_notification {
    (
        $(#[$meta:meta])*
        pub struct $name:ident = $class:literal;
        $(
            $(#[$setter_meta:meta])*
            $setter:ident($add:ident, $key:literal: $ty:ty);
        )*
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $name($crate::FirebaseOptions);

        impl $name {
            /// The PHP class name.
            pub const CLASS: &'static str = $class;

            /// `new X($target, $options, $data)`: `$options` is the
            /// notification.
            #[must_use]
            pub fn new(
                target: &str,
                options: php2rs_compatibility_tools::value::PhpArray,
                data: php2rs_compatibility_tools::value::PhpArray,
            ) -> Self {
                symfony_deprecation_contracts::trigger_deprecation(
                    b"symfony/firebase-notifier",
                    b"8.2",
                    format!(
                        "Using {} class is deprecated, use {} instead.",
                        Self::CLASS,
                        $crate::FirebaseOptions::CLASS
                    )
                    .as_bytes(),
                );

                Self($crate::FirebaseOptions::new(
                    target,
                    php2rs_compatibility_tools::value::PhpArray::from_iter([(
                        "notification",
                        php2rs_compatibility_tools::value::Value::Array(options),
                    )]),
                    data,
                ))
            }

            /// The `$targetType` argument of the constructor.
            #[must_use]
            pub fn with_target_type(self, target_type: $crate::TargetType) -> Self {
                Self(self.0.with_target_type(target_type))
            }

            /// `title($title)`.
            #[must_use]
            pub fn title(self, title: &str) -> Self {
                Self(self.0.title(title))
            }

            /// `body($body)`.
            #[must_use]
            pub fn body(self, body: &str) -> Self {
                Self(self.0.body(body))
            }

            /// `image($image)`.
            #[must_use]
            pub fn image(self, image: &str) -> Self {
                Self(self.0.image(image))
            }

            /// `data($data)`.
            #[must_use]
            pub fn data(self, data: php2rs_compatibility_tools::value::PhpArray) -> Self {
                Self(self.0.data(data))
            }

            /// `notification($notification)`.
            #[must_use]
            pub fn notification(self, notification: php2rs_compatibility_tools::value::PhpArray) -> Self {
                Self(self.0.notification(notification))
            }

            /// `android($android)`.
            #[must_use]
            pub fn android(self, android: php2rs_compatibility_tools::value::PhpArray) -> Self {
                Self(self.0.android(android))
            }

            /// `webpush($webpush)`.
            #[must_use]
            pub fn webpush(self, webpush: php2rs_compatibility_tools::value::PhpArray) -> Self {
                Self(self.0.webpush(webpush))
            }

            /// `apns($apns)`.
            #[must_use]
            pub fn apns(self, apns: php2rs_compatibility_tools::value::PhpArray) -> Self {
                Self(self.0.apns(apns))
            }

            /// `fcmOptions($fcmOptions)`.
            #[must_use]
            pub fn fcm_options(self, fcm_options: php2rs_compatibility_tools::value::PhpArray) -> Self {
                Self(self.0.fcm_options(fcm_options))
            }

            $(
                $(#[$setter_meta])*
                #[must_use]
                pub fn $setter(self, value: $ty) -> Self {
                    Self(self.0.$add($key, php2rs_compatibility_tools::value::Value::from(value)))
                }
            )*
        }

        impl symfony_notifier::message::MessageOptionsInterface for $name {
            fn to_array(&self) -> php2rs_compatibility_tools::value::PhpArray {
                self.0.to_array()
            }

            fn recipient_id(&self) -> Option<String> {
                self.0.recipient_id()
            }

            fn class(&self) -> String {
                Self::CLASS.to_owned()
            }
        }
    };
}

pub(crate) use firebase_notification;

/// `$options instanceof FirebaseOptions`.
#[must_use]
pub fn is_firebase_options(options: &dyn MessageOptionsInterface) -> bool {
    let options = options as &dyn Any;
    options.is::<FirebaseOptions>()
        || options.is::<AndroidNotification>()
        || options.is::<IOSNotification>()
        || options.is::<WebNotification>()
}
