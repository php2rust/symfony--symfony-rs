//! [`array_options!`](crate::array_options): many bridges' options are a
//! PHP array with one fluent setter per key (`$this->options[$key] =
//! $value; return $this;`) and `toArray()` returns that array. The macro
//! writes such a class: a by-value builder over a `PhpArray`.
//!
//! Upstream: none

/// Writes an options class whose setters set one key of a PHP array.
///
/// ```ignore
/// php2rs_rustfony_notifier::array_options! {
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
        $crate::array_builder! {
            $(#[$meta])*
            pub struct $name = $class;
            $(
                $(#[$setter_meta])*
                $setter($key: $ty);
            )*
        }

        impl $crate::message::MessageOptionsInterface for $name {
            fn to_array(&self) -> ::php2rs_compatibility_tools::value::PhpArray {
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

/// Writes a class that is a PHP array with one fluent setter per key and a
/// `toArray()` (the options of [`array_options!`](crate::array_options),
/// and objects such as a bridge's embeds or blocks).
#[macro_export]
macro_rules! array_builder {
    (
        $(#[$meta:meta])*
        pub struct $name:ident = $class:literal;
        $(
            $(#[$setter_meta:meta])*
            $setter:ident($key:literal: $ty:ty);
        )*
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default)]
        pub struct $name {
            options: ::php2rs_compatibility_tools::value::PhpArray,
        }

        impl $name {
            /// The PHP class name.
            pub const CLASS: &'static str = $class;

            /// `new Class($options)`.
            #[must_use]
            pub fn new(options: ::php2rs_compatibility_tools::value::PhpArray) -> Self {
                Self { options }
            }

            /// `$this->options[$key] = $value`.
            #[must_use]
            pub fn set(mut self, key: &str, value: ::php2rs_compatibility_tools::value::Value) -> Self {
                self.options.insert(key, value);
                self
            }

            /// `$this->options` (read).
            #[must_use]
            pub fn options(&self) -> &::php2rs_compatibility_tools::value::PhpArray {
                &self.options
            }

            /// `$this->options` (write).
            pub fn options_mut(&mut self) -> &mut ::php2rs_compatibility_tools::value::PhpArray {
                &mut self.options
            }

            /// `toArray()`.
            #[must_use]
            pub fn array(&self) -> ::php2rs_compatibility_tools::value::PhpArray {
                self.options.clone()
            }

            $(
                $(#[$setter_meta])*
                #[must_use]
                pub fn $setter(self, value: $ty) -> Self {
                    self.set($key, ::php2rs_compatibility_tools::value::Value::from(value))
                }
            )*
        }
    };
}
