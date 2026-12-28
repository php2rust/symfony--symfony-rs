//! Port of symfony/translation's Resources/functions.php: the `t()`
//! helper, a short way to make a [`TranslatableMessage`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Resources/functions.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString};

use crate::translatable_message::TranslatableMessage;

/// `t($message, $parameters, $domain)`:
/// `new TranslatableMessage($message, $parameters, $domain)`.
#[must_use]
pub fn t(
    message: impl Into<PhpString>,
    parameters: PhpArray,
    domain: Option<&str>,
) -> TranslatableMessage {
    TranslatableMessage::new(message, parameters, domain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_makes_the_translatable_message() {
        let mut parameters = PhpArray::new();
        parameters.insert(
            "%name%",
            php2rs_compatibility_tools::value::Value::from("Fabien"),
        );
        assert_eq!(
            TranslatableMessage::new("Hello %name%", parameters.clone(), Some("greetings")),
            t("Hello %name%", parameters, Some("greetings"))
        );
    }
}
