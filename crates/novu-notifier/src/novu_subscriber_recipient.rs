//! Port of Symfony\Component\Notifier\Bridge\Novu\NovuSubscriberRecipient.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/novu-notifier NovuSubscriberRecipient.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_notifier::recipient::RecipientInterface;

use crate::NovuOptions;

fn deprecated(message: &str) {
    symfony_deprecation_contracts::trigger_deprecation(
        b"symfony/novu-notifier",
        b"8.2",
        message.as_bytes(),
    );
}

/// `class NovuSubscriberRecipient implements RecipientInterface`.
#[derive(Debug, Clone, Default)]
pub struct NovuSubscriberRecipient {
    subscriber_id: String,
    first_name: Option<String>,
    last_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    avatar: Option<String>,
    locale: Option<String>,
    overrides: PhpArray,
}

impl NovuSubscriberRecipient {
    /// `NovuSubscriberRecipient::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\Novu\\NovuSubscriberRecipient";

    /// `new NovuSubscriberRecipient($subscriberId, $firstName, $lastName,
    /// $email, $phone, $avatar, $locale, $overrides)`.
    #[expect(
        clippy::too_many_arguments,
        reason = "upstream's constructor has eight parameters"
    )]
    #[must_use]
    pub fn new(
        subscriber_id: &str,
        first_name: Option<&str>,
        last_name: Option<&str>,
        email: Option<&str>,
        phone: Option<&str>,
        avatar: Option<&str>,
        locale: Option<&str>,
        overrides: PhpArray,
    ) -> Self {
        if !overrides.is_empty() {
            deprecated(&format!(
                "Passing \"$overrides\" to \"{}::__construct()\" is deprecated, pass them to \"{}\" instead.",
                Self::CLASS,
                NovuOptions::CLASS
            ));
        }

        Self {
            subscriber_id: subscriber_id.to_owned(),
            first_name: first_name.map(str::to_owned),
            last_name: last_name.map(str::to_owned),
            email: email.map(str::to_owned),
            phone: phone.map(str::to_owned),
            avatar: avatar.map(str::to_owned),
            locale: locale.map(str::to_owned),
            overrides,
        }
    }

    /// `getSubscriberId()`.
    #[must_use]
    pub fn get_subscriber_id(&self) -> &str {
        &self.subscriber_id
    }

    /// `getFirstName()`.
    #[must_use]
    pub fn get_first_name(&self) -> Option<&str> {
        self.first_name.as_deref()
    }

    /// `getLastName()`.
    #[must_use]
    pub fn get_last_name(&self) -> Option<&str> {
        self.last_name.as_deref()
    }

    /// `getEmail()`.
    #[must_use]
    pub fn get_email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    /// `getPhone()`.
    #[must_use]
    pub fn get_phone(&self) -> Option<&str> {
        self.phone.as_deref()
    }

    /// `getAvatar()`.
    #[must_use]
    pub fn get_avatar(&self) -> Option<&str> {
        self.avatar.as_deref()
    }

    /// `getLocale()`.
    #[must_use]
    pub fn get_locale(&self) -> Option<&str> {
        self.locale.as_deref()
    }

    /// `getOverrides()`: deprecated since Symfony 8.2, give the overrides
    /// to [`NovuOptions`].
    #[must_use]
    pub fn get_overrides(&self) -> &PhpArray {
        deprecated(&format!(
            "The \"{}::getOverrides()\" method is deprecated, pass overrides to \"{}\" instead.",
            Self::CLASS,
            NovuOptions::CLASS
        ));

        &self.overrides
    }
}

impl RecipientInterface for NovuSubscriberRecipient {
    fn class(&self) -> &str {
        Self::CLASS
    }
}
