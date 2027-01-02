//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\MicrosoftTeamsOptions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier MicrosoftTeamsOptions.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_notifier::message::MessageOptionsInterface;
use symfony_notifier::notification::Notification;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::{Error, Result};

use crate::action::ActionInterface;
use crate::append;
use crate::section::{Section, SectionInterface};

const MAX_ACTIONS: usize = 4;

/// `final class MicrosoftTeamsOptions implements MessageOptionsInterface`.
#[derive(Debug, Clone, Default)]
pub struct MicrosoftTeamsOptions {
    options: PhpArray,
}

impl MicrosoftTeamsOptions {
    /// `MicrosoftTeamsOptions::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Bridge\\MicrosoftTeams\\MicrosoftTeamsOptions";

    /// `new MicrosoftTeamsOptions($options)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a `themeColor` that is not a hex
    /// color, or for more than 4 `potentialAction` entries.
    pub fn new(options: PhpArray) -> Result<Self> {
        if let Some(theme_color) = options.get(&Key::from("themeColor")) {
            Self::validate_theme_color(&text(theme_color))?;
        }

        let options = Self { options };
        Self::validate_number_of_actions(options.number_of_actions())?;
        Ok(options)
    }

    /// `MicrosoftTeamsOptions::fromNotification($notification)`.
    #[must_use]
    pub fn from_notification(notification: &Notification) -> Self {
        let options = Self::default()
            .title(&notification.get_subject())
            .text(&notification.get_content());

        let exception = notification.get_exception_as_string();
        if Value::from(exception.as_str()).is_truthy() {
            return options.section(&Section::new().text(&exception));
        }

        options
    }

    /// `recipient($path)`: the hook path (anything after
    /// `https://outlook.office.com`).
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a path that does not start with
    /// `/webhookb2/`.
    pub fn recipient(mut self, path: &str) -> Result<Self> {
        if !path.starts_with("/webhookb2/") {
            return Err(Error::invalid_argument(format!(
                "\"{}\" require recipient id format to be \"/webhookb2/{{uuid}}@{{uuid}}/IncomingWebhook/{{id}}/{{uuid}}\", \"{path}\" given.",
                Self::CLASS
            )));
        }

        self.options.insert("recipient_id", Value::from(path));
        Ok(self)
    }

    /// `summary($summary)`: a Markdown string.
    #[must_use]
    pub fn summary(mut self, summary: &str) -> Self {
        self.options.insert("summary", Value::from(summary));
        self
    }

    /// `title($title)`.
    #[must_use]
    pub fn title(mut self, title: &str) -> Self {
        self.options.insert("title", Value::from(title));
        self
    }

    /// `text($text)`.
    #[must_use]
    pub fn text(mut self, text: &str) -> Self {
        self.options.insert("text", Value::from(text));
        self
    }

    /// `themeColor($themeColor)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a color that is not a hex color.
    pub fn theme_color(mut self, theme_color: &str) -> Result<Self> {
        Self::validate_theme_color(theme_color)?;

        self.options.insert("themeColor", Value::from(theme_color));
        Ok(self)
    }

    /// `section($section)`.
    #[must_use]
    pub fn section(mut self, section: &dyn SectionInterface) -> Self {
        append(
            &mut self.options,
            "sections",
            Value::Array(section.to_array()),
        );
        self
    }

    /// `action($action)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the card has 4 actions already.
    pub fn action(mut self, action: &dyn ActionInterface) -> Result<Self> {
        Self::validate_number_of_actions(self.number_of_actions() + 1)?;

        append(
            &mut self.options,
            "potentialAction",
            Value::Array(action.to_array()),
        );
        Ok(self)
    }

    /// `expectedActor($actor)`.
    #[must_use]
    pub fn expected_actor(mut self, actor: &str) -> Self {
        append(&mut self.options, "expectedActors", Value::from(actor));
        self
    }

    /// `\count($this->options['potentialAction'] ?? [])`.
    fn number_of_actions(&self) -> usize {
        match self.options.get(&Key::from("potentialAction")) {
            Some(Value::Array(actions)) => actions.len(),
            _ => 0,
        }
    }

    /// `validateNumberOfActions($number)`.
    fn validate_number_of_actions(number: usize) -> Result<()> {
        if number > MAX_ACTIONS {
            return Err(Error::invalid_argument(format!(
                "MessageCard maximum number of \"potentialAction\" has been reached ({MAX_ACTIONS})."
            )));
        }
        Ok(())
    }

    /// `validateThemeColor($themeColor)`.
    fn validate_theme_color(theme_color: &str) -> Result<()> {
        let valid = Pcre::new(b"/^#([0-9a-f]{6}|[0-9a-f]{3})$/i")
            .and_then(|pcre| {
                pcre.is_match(theme_color.as_bytes())
                    .map_err(|error| php2rs_compatibility_tools::regex::PcreError::Compile(error.0))
            })
            .map_err(|error| Error::logic(error.to_string()))?;
        if !valid {
            return Err(Error::invalid_argument(
                "MessageCard themeColor must have a valid hex color format.",
            ));
        }
        Ok(())
    }
}

impl MessageOptionsInterface for MicrosoftTeamsOptions {
    fn to_array(&self) -> PhpArray {
        let mut options = self.options.clone();
        options.insert("@type", Value::from("MessageCard"));
        options.insert("@context", Value::from("https://schema.org/extensions"));
        options
    }

    fn recipient_id(&self) -> Option<String> {
        match self.options.get(&Key::from("recipient_id")) {
            None | Some(Value::Null) => None,
            Some(recipient_id) => Some(text(recipient_id)),
        }
    }

    fn class(&self) -> String {
        Self::CLASS.to_owned()
    }
}
