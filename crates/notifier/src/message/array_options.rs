//! [`array_options!`](crate::array_options): many bridges' options are a
//! PHP array with one fluent setter per key (`$this->options[$key] =
//! $value; return $this;`) and `toArray()` returns that array. The macro
//! writes such a class: a by-value builder over a `PhpArray`.
//!
//! Upstream: none

/// Writes an options class whose setters set one key of a PHP array.
///
/// ```ignore
/// symfony_notifier::array_options! {
///     /// `final class FooOptions implements MessageOptionsInterface`.
///     pub struct FooOptions = "Symfony\\Component\\Notifier\\Bridge\\Foo\\FooOptions";
///     recipient_id: |_options| None;
///     /// `tag($tag)`.
///     tag("tag": &str);
/// }
/// ```
#[macro_export]
macro_rules! array_options {
    (
        $(#[$meta:meta])*
        pub struct $name:ident = $class:literal;
        recipient_id: |$options:ident| $recipient:expr;
        $(
            $(#[$setter_meta:meta])*
            $setter:ident($key:literal: $ty:ty);
        )*
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default)]
        pub struct $name {
            options: ::php_value::PhpArray,
        }

        impl $name {
            /// `Options::class`.
            pub const CLASS: &'static str = $class;

            /// `new Options($options)`.
            #[must_use]
            pub fn new(options: ::php_value::PhpArray) -> Self {
                Self { options }
            }

            /// `$this->options[$key] = $value`.
            #[must_use]
            pub fn set(mut self, key: &str, value: ::php_value::Value) -> Self {
                self.options.insert(key, value);
                self
            }

            $(
                $(#[$setter_meta])*
                #[must_use]
                pub fn $setter(self, value: $ty) -> Self {
                    self.set($key, ::php_value::Value::from(value))
                }
            )*
        }

        impl $crate::message::MessageOptionsInterface for $name {
            fn to_array(&self) -> ::php_value::PhpArray {
                self.options.clone()
            }

            fn recipient_id(&self) -> Option<String> {
                let $options = &self.options;
                $recipient
            }

            fn class(&self) -> String {
                Self::CLASS.to_owned()
            }
        }
    };
}
