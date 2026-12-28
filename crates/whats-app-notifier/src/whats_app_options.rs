//! Port of Symfony\Component\Notifier\Bridge\WhatsApp\WhatsAppOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/whats-app-notifier WhatsAppOptions.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::transport::http_support::nullable;

/// The template of a message: the array `{name, languageCode,
/// bodyParameters}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub name: String,
    pub language_code: String,
    /// The values of the template's `{{1}}`, `{{2}}`, … body variables.
    pub body_parameters: Vec<String>,
}

/// `final class WhatsAppOptions implements MessageOptionsInterface`.
///
/// `WhatsApp` Cloud API messages are either a pre-approved template
/// (required for business-initiated messages outside the 24h customer
/// service window) or free-form text (only allowed inside that window).
/// [`template`](Self::template) selects the former; without it the
/// `ChatMessage` subject is sent as free text.
#[derive(Debug, Clone, Default)]
pub struct WhatsAppOptions {
    recipient_phone_number: Option<String>,
    template: Option<Template>,
}

impl WhatsAppOptions {
    /// `WhatsAppOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\WhatsApp\\WhatsAppOptions";

    /// `recipientPhoneNumber($phoneNumber)`: in E.164 format, with or
    /// without a leading `+`.
    #[must_use]
    pub fn recipient_phone_number(mut self, phone_number: &str) -> Self {
        self.recipient_phone_number = Some(phone_number.to_owned());
        self
    }

    /// `getTemplate()`.
    #[must_use]
    pub fn get_template(&self) -> Option<&Template> {
        self.template.as_ref()
    }

    /// `template($name, $languageCode, $bodyParameters)`.
    #[must_use]
    pub fn template(mut self, name: &str, language_code: &str, body_parameters: &[&str]) -> Self {
        self.template = Some(Template {
            name: name.to_owned(),
            language_code: language_code.to_owned(),
            body_parameters: body_parameters.iter().map(ToString::to_string).collect(),
        });
        self
    }
}

impl MessageOptionsInterface for WhatsAppOptions {
    fn to_array(&self) -> PhpArray {
        let template = self.template.as_ref().map_or(Value::Null, |template| {
            let parameters = template.body_parameters.iter();
            Value::Array(PhpArray::from_iter([
                ("name", Value::from(template.name.as_str())),
                ("languageCode", Value::from(template.language_code.as_str())),
                (
                    "bodyParameters",
                    Value::Array(PhpArray::list(parameters.map(|p| Value::from(p.as_str())))),
                ),
            ]))
        });
        PhpArray::from_iter([
            (
                "recipientPhoneNumber",
                nullable(self.recipient_phone_number.as_deref()),
            ),
            ("template", template),
        ])
    }

    fn recipient_id(&self) -> Option<String> {
        self.recipient_phone_number.clone()
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
