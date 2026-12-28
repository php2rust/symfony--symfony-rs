//! Port of Symfony\Component\Notifier\Bridge\Novu\NovuOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/novu-notifier NovuOptions.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;

/// `class NovuOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct NovuOptions {
    subscriber_id: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    avatar: Option<String>,
    locale: Option<String>,
    overrides: PhpArray,
    options: PhpArray,
    context: PhpArray,
}

impl NovuOptions {
    /// `NovuOptions::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Bridge\\Novu\\NovuOptions";

    /// `new NovuOptions($subscriberId, $firstName, $lastName, $email,
    /// $phone, $avatar, $locale, $overrides, $options)`.
    #[expect(
        clippy::too_many_arguments,
        reason = "upstream's constructor has nine parameters"
    )]
    #[must_use]
    pub fn new(
        subscriber_id: Option<&str>,
        first_name: Option<&str>,
        last_name: Option<&str>,
        email: Option<&str>,
        phone: Option<&str>,
        avatar: Option<&str>,
        locale: Option<&str>,
        overrides: PhpArray,
        options: PhpArray,
    ) -> Self {
        Self {
            subscriber_id: subscriber_id.map(str::to_owned),
            first_name: first_name.map(str::to_owned),
            last_name: last_name.map(str::to_owned),
            email: email.map(str::to_owned),
            phone: phone.map(str::to_owned),
            avatar: avatar.map(str::to_owned),
            locale: locale.map(str::to_owned),
            overrides,
            options,
            context: PhpArray::new(),
        }
    }

    /// The `$context` argument of the constructor.
    ///
    /// See <https://docs.novu.co/platform/workflow/advanced-features/contexts/manage-contexts>.
    #[must_use]
    pub fn with_context(mut self, context: PhpArray) -> Self {
        self.context = context;
        self
    }
}

fn nullable(value: Option<&String>) -> Value {
    value.map_or(Value::Null, |value| Value::from(value.as_str()))
}

impl MessageOptionsInterface for NovuOptions {
    /// `toArray()`: `array_merge($this->options, [...])`.
    fn to_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        for (key, value) in self.options.iter() {
            match key {
                // array_merge() renumbers integer keys.
                Key::Int(_) => {
                    let _ = array.push(value.clone());
                }
                Key::Str(_) => array.insert(key.clone(), value.clone()),
            }
        }
        array.insert("firstName", nullable(self.first_name.as_ref()));
        array.insert("lastName", nullable(self.last_name.as_ref()));
        array.insert("email", nullable(self.email.as_ref()));
        array.insert("phone", nullable(self.phone.as_ref()));
        array.insert("avatar", nullable(self.avatar.as_ref()));
        array.insert("locale", nullable(self.locale.as_ref()));
        array.insert("overrides", Value::Array(self.overrides.clone()));
        array.insert("context", Value::Array(self.context.clone()));

        array
    }

    fn recipient_id(&self) -> Option<String> {
        self.subscriber_id.clone()
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
