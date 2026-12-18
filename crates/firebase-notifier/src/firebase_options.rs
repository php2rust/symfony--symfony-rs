//! Port of Symfony\Component\Notifier\Bridge\Firebase\FirebaseOptions.
//!
//! The abstract class is a plain struct here (what an anonymous subclass
//! is); [`AndroidNotification`](crate::notification::AndroidNotification),
//! [`IOSNotification`](crate::notification::IOSNotification) and
//! [`WebNotification`](crate::notification::WebNotification) are its
//! subclasses.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier FirebaseOptions.php

use std::any::Any;

use php_value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

use crate::notification::{AndroidNotification, IOSNotification, WebNotification};

/// Declares a `FirebaseOptions` class: the constructor, `toArray()`,
/// `getRecipientId()`, `title()`, `body()`, `data()` and the class's own
/// setters of `$options`.
macro_rules! firebase_options {
    (
        $(#[$meta:meta])*
        pub struct $name:ident = $class:literal;
        $(
            $(#[$setter_meta:meta])*
            $setter:ident($key:literal: $ty:ty);
        )*
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $name {
            to: String,
            options: php_value::PhpArray,
            data: php_value::PhpArray,
        }

        impl $name {
            /// The PHP class name.
            pub const CLASS: &'static str = $class;

            /// `new X($to, $options, $data)`.
            #[must_use]
            pub fn new(to: &str, options: php_value::PhpArray, data: php_value::PhpArray) -> Self {
                Self {
                    to: to.to_owned(),
                    options,
                    data,
                }
            }

            /// `title($title)`.
            #[must_use]
            pub fn title(mut self, title: &str) -> Self {
                self.options.insert("title", php_value::Value::from(title));
                self
            }

            /// `body($body)`.
            #[must_use]
            pub fn body(mut self, body: &str) -> Self {
                self.options.insert("body", php_value::Value::from(body));
                self
            }

            /// `data($data)`.
            #[must_use]
            pub fn data(mut self, data: php_value::PhpArray) -> Self {
                self.data = data;
                self
            }

            $(
                $(#[$setter_meta])*
                #[must_use]
                pub fn $setter(mut self, value: $ty) -> Self {
                    self.options.insert($key, php_value::Value::from(value));
                    self
                }
            )*
        }

        impl symfony_notifier::message::MessageOptionsInterface for $name {
            fn to_array(&self) -> php_value::PhpArray {
                $crate::firebase_options::to_array(&self.to, &self.options, &self.data)
            }

            fn recipient_id(&self) -> Option<String> {
                Some(self.to.clone())
            }

            fn class(&self) -> String {
                Self::CLASS.to_owned()
            }
        }
    };
}

pub(crate) use firebase_options;

/// `['to' => $to, 'notification' => $options, 'data' => $data]`.
pub(crate) fn to_array(to: &str, options: &PhpArray, data: &PhpArray) -> PhpArray {
    PhpArray::from_iter([
        ("to", Value::from(to)),
        ("notification", Value::Array(options.clone())),
        ("data", Value::Array(data.clone())),
    ])
}

firebase_options! {
    /// `abstract class FirebaseOptions implements MessageOptionsInterface`.
    pub struct FirebaseOptions = "Symfony\\Component\\Notifier\\Bridge\\Firebase\\FirebaseOptions";
}

/// `$options instanceof FirebaseOptions`.
#[must_use]
pub fn is_firebase_options(options: &dyn MessageOptionsInterface) -> bool {
    let options = options as &dyn Any;
    options.is::<FirebaseOptions>()
        || options.is::<AndroidNotification>()
        || options.is::<IOSNotification>()
        || options.is::<WebNotification>()
}
