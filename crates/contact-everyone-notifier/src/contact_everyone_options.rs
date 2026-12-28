//! Port of Symfony\Component\Notifier\Bridge\ContactEveryone\ContactEveryoneOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/contact-everyone-notifier ContactEveryoneOptions.php

use php2rs_compatibility_tools::value::Value;

symfony_notifier::array_options! {
    /// `final class ContactEveryoneOptions implements MessageOptionsInterface`.
    pub struct ContactEveryoneOptions = "Symfony\\Component\\Notifier\\Bridge\\ContactEveryone\\ContactEveryoneOptions";
    recipient_id: |_options| None;
    /// `diffusionName($diffusionName)`.
    diffusion_name("diffusionname": &str);
    /// `category($category)`.
    category("category": &str);
    /// `locale($locale)`.
    locale("locale": &str);
}

impl ContactEveryoneOptions {
    /// `unicode($unicode)`: `xcharset` is `'true'` or `'false'`.
    #[must_use]
    pub fn unicode(self, unicode: bool) -> Self {
        self.set(
            "xcharset",
            Value::from(if unicode { "true" } else { "false" }),
        )
    }
}
