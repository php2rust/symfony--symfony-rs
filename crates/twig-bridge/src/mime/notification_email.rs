//! Port of Symfony\Bridge\Twig\Mime\NotificationEmail.php: a
//! `TemplatedEmail` with the templates of a theme, an importance, a
//! content, an action and an exception.
//!
//! A `NotificationEmail` is a `TemplatedEmail` with a [`Notification`]
//! state; its own methods are [`NotificationEmailExt`]'s.
//!
//! Its constructor checks that the CSS inliner and Inky Twig extensions
//! are installed, and `markdown()` checks the Markdown one: php2rust's
//! Twig has them (twig-rs `extra`), so these checks pass. The templates of
//! the themes use them; an application compiles them with these
//! extensions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Mime/NotificationEmail.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_error_handler::{FlattenException, Throwable};
use symfony_mime::header::{HeaderBody, HeaderType, Headers};
use symfony_mime::part::{DataPart, Part};
use symfony_mime::{Class, Email, Error, Result};

use super::templated_email::{
    TemplatedEmail, argument_array, array, property_type_error, state_mut,
};

/// `Symfony\Bridge\Twig\Mime\NotificationEmail`.
pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Mime\\NotificationEmail";

/// `NotificationEmail::IMPORTANCE_URGENT`.
pub const IMPORTANCE_URGENT: &str = "urgent";
/// `NotificationEmail::IMPORTANCE_HIGH`.
pub const IMPORTANCE_HIGH: &str = "high";
/// `NotificationEmail::IMPORTANCE_MEDIUM`.
pub const IMPORTANCE_MEDIUM: &str = "medium";
/// `NotificationEmail::IMPORTANCE_LOW`.
pub const IMPORTANCE_LOW: &str = "low";

/// The state a `NotificationEmail` adds to a `TemplatedEmail`.
#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub(super) theme: String,
    /// The private `$context`, with the notification's entries.
    pub(super) context: PhpArray,
    pub(super) rendered: bool,
}

impl Default for Notification {
    fn default() -> Self {
        let mut context = PhpArray::new();
        context.insert("importance", Value::from(IMPORTANCE_LOW));
        context.insert("content", Value::from(""));
        context.insert("exception", Value::Bool(false));
        context.insert("action_text", Value::Null);
        context.insert("action_url", Value::Null);
        context.insert("markdown", Value::Bool(false));
        context.insert("raw", Value::Bool(false));
        context.insert(
            "footer_text",
            Value::from("Notification email sent by Symfony"),
        );
        Self {
            theme: "default".to_owned(),
            context,
            rendered: false,
        }
    }
}

/// `determinePriority($importance)`.
fn determine_priority(importance: &[u8]) -> &'static str {
    if importance == IMPORTANCE_URGENT.as_bytes() {
        "1 (Highest)"
    } else if importance == IMPORTANCE_HIGH.as_bytes() {
        "2 (High)"
    } else if importance == IMPORTANCE_MEDIUM.as_bytes() {
        "3 (Normal)"
    } else {
        "4 (Low)"
    }
}

/// `$value` as PHP's truthiness tests it.
fn truthy(value: Option<&Value>) -> bool {
    value.is_some_and(Value::is_truthy)
}

impl Notification {
    /// `getTextTemplate()` (`ext` `txt`) or `getHtmlTemplate()` (`html`):
    /// the parent's template, else the theme's.
    pub(super) fn template(&self, parent: Option<&str>, ext: &str) -> String {
        match parent {
            Some(template) if !template.is_empty() && template != "0" => template.to_owned(),
            _ => format!("@email/{}/notification/body.{ext}.twig", self.theme),
        }
    }

    /// `context($context)`: the notification's entries are set here; the
    /// others are given back for `parent::context()`.
    pub(super) fn set_context(&mut self, context: &PhpArray) -> PhpArray {
        let mut parent_context = PhpArray::new();
        for (key, value) in context.iter() {
            if self.context.contains_key(key) {
                self.context.insert(key.clone(), value.clone());
            } else {
                parent_context.insert(key.clone(), value.clone());
            }
        }
        parent_context
    }

    /// `getPreparedHeaders()`: the priority of the importance and
    /// `[IMPORTANCE] subject` as the subject when the e-mail has an
    /// importance.
    pub(super) fn prepare_headers(&self, email: &Email, headers: &mut Headers) -> Result<()> {
        let importance = self.context.get(&Key::from("importance"));
        if truthy(importance) {
            let importance = importance
                .and_then(Value::to_php_string)
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec());
            if !headers.has("X-Priority") {
                headers.add_text_header("X-Priority", determine_priority(&importance))?;
            }
            let mut subject = b"[".to_vec();
            subject.extend_from_slice(&importance.to_ascii_uppercase());
            subject.extend_from_slice(b"] ");
            subject.extend_from_slice(&email.get_subject().unwrap_or_default());
            headers.set_header_body(HeaderType::Text, "Subject", HeaderBody::Text(subject))?;
        }
        Ok(())
    }

    /// `__serialize()`: `[$this->context, $this->theme, $this->rendered,
    /// parent::__serialize()]`.
    pub(super) fn data(&self, templated_data: PhpArray) -> PhpArray {
        PhpArray::list([
            Value::Array(self.context.clone()),
            Value::from(self.theme.as_str()),
            Value::Bool(self.rendered),
            Value::Array(templated_data),
        ])
    }
}

/// `NotificationEmail::__unserialize($data)`: the state, and the data of
/// `Email::__unserialize()`.
///
/// # Errors
///
/// The `BadMethodCallException` of a `Stringable` theme, the `TypeError`
/// of a value its property cannot hold, what `TemplatedEmail` throws.
pub(super) fn read(data: &PhpArray) -> Result<(TemplatedEmail, PhpArray)> {
    let get = |i: i64| data.get(&Key::Int(i));
    if matches!(get(1), Some(Value::Object(o)) if o.is_stringable()) {
        return Err(Error::new(
            Class::BadMethodCall,
            format!("Cannot unserialize {CLASS}"),
        ));
    }

    let mut notification = Notification::default();
    let parent_data = match data.len() {
        4 => {
            notification.rendered = bool_property(get(2), "rendered")?;
            get(3)
        }
        3 => get(2),
        // Backwards compatibility for deserializing data structures that
        // were serialized without the theme
        _ => get(1),
    };
    notification.context = array(get(0), CLASS, "context")?;
    if data.len() >= 3 {
        notification.theme = string_property(get(1), "theme")?;
    }

    let parent_data = argument_array(parent_data, TemplatedEmail::CLASS)?;
    let (mut templated, email_data) = TemplatedEmail::read(&parent_data)?;
    templated.notification = Some(notification);
    Ok((templated, email_data))
}

/// The `string` property `$property` assigned `value` (coercive mode).
fn string_property(value: Option<&Value>, property: &str) -> Result<String> {
    match value {
        Some(scalar @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
            Ok(scalar
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned()))
        }
        other => Err(property_type_error(CLASS, property, "string", other)),
    }
}

/// The `bool` property `$property` assigned `value` (coercive mode).
fn bool_property(value: Option<&Value>, property: &str) -> Result<bool> {
    match value {
        Some(scalar @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
            Ok(scalar.is_truthy())
        }
        other => Err(property_type_error(CLASS, property, "bool", other)),
    }
}

/// `NotificationEmail`'s constructors.
#[derive(Debug, Clone, Copy)]
pub struct NotificationEmail;

impl NotificationEmail {
    /// `Symfony\Bridge\Twig\Mime\NotificationEmail`.
    pub const CLASS: &'static str = CLASS;

    /// `new NotificationEmail($headers, $body)`.
    pub fn create(headers: Option<Headers>, body: Option<Part>) -> Email {
        let mut email = TemplatedEmail::create(headers, body);
        if let Some(state) = email.subclass_of_mut::<TemplatedEmail>() {
            state.notification = Some(Notification::default());
        }
        email
    }

    /// `NotificationEmail::asPublicEmail($headers, $body)`: a notification
    /// for users that are not administrators.
    pub fn as_public_email(headers: Option<Headers>, body: Option<Part>) -> Email {
        let mut email = Self::create(headers, body);
        if let Some(notification) = notification(&mut email) {
            notification.mark_as_public();
        }
        email
    }
}

/// The notification state of `email`, if it is a `NotificationEmail`.
fn notification(email: &mut Email) -> Option<&mut Notification> {
    email
        .subclass_of_mut::<TemplatedEmail>()?
        .notification
        .as_mut()
}

/// The notification state of `email`, or the `Error` of `method`.
fn notification_mut<'a>(email: &'a mut Email, method: &str) -> Result<&'a mut Notification> {
    let class = email.class();
    if state_mut(email, method)?.notification.is_none() {
        return Err(Error::new(
            Class::PhpError,
            format!("Call to undefined method {class}::{method}()"),
        ));
    }
    notification(email).ok_or_else(|| Error::new(Class::PhpError, method.to_owned()))
}

impl Notification {
    /// `markAsPublic()`.
    fn mark_as_public(&mut self) {
        self.context.insert("importance", Value::Null);
        self.context.insert("footer_text", Value::Null);
    }

    /// `content($content, $raw)`.
    fn content(&mut self, content: &str, raw: bool) {
        self.context.insert("content", Value::from(content));
        self.context.insert("raw", Value::Bool(raw));
    }
}

/// The methods of `NotificationEmail`.
pub trait NotificationEmailExt {
    /// `markAsPublic()`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` when the e-mail is not a `NotificationEmail`; so for
    /// all the methods.
    fn mark_as_public(&mut self) -> Result<&mut Self>;

    /// `markdown($content)`.
    #[expect(clippy::missing_errors_doc, reason = "see mark_as_public()")]
    fn markdown(&mut self, content: &str) -> Result<&mut Self>;

    /// `content($content, $raw)`.
    #[expect(clippy::missing_errors_doc, reason = "see mark_as_public()")]
    fn content(&mut self, content: &str, raw: bool) -> Result<&mut Self>;

    /// `action($text, $url)`.
    #[expect(clippy::missing_errors_doc, reason = "see mark_as_public()")]
    fn action(&mut self, text: &str, url: &str) -> Result<&mut Self>;

    /// `importance($importance)`.
    #[expect(clippy::missing_errors_doc, reason = "see mark_as_public()")]
    fn importance(&mut self, importance: &str) -> Result<&mut Self>;

    /// `exception($exception)` of a `\Throwable`: as a `FlattenException`.
    #[expect(clippy::missing_errors_doc, reason = "see mark_as_public()")]
    fn exception(&mut self, exception: &dyn Throwable) -> Result<&mut Self>;

    /// `exception($exception)` of a `FlattenException`: its text as an
    /// `exception.txt` attachment, the importance urgent, its message as
    /// the subject when there is none.
    #[expect(clippy::missing_errors_doc, reason = "see mark_as_public()")]
    fn flatten_exception(&mut self, exception: &FlattenException) -> Result<&mut Self>;

    /// `theme($theme)`.
    #[expect(clippy::missing_errors_doc, reason = "see mark_as_public()")]
    fn theme(&mut self, theme: &str) -> Result<&mut Self>;
}

impl NotificationEmailExt for Email {
    fn mark_as_public(&mut self) -> Result<&mut Self> {
        notification_mut(self, "markAsPublic")?.mark_as_public();
        Ok(self)
    }

    fn markdown(&mut self, content: &str) -> Result<&mut Self> {
        let notification = notification_mut(self, "markdown")?;
        notification.context.insert("markdown", Value::Bool(true));
        notification.content(content, false);
        Ok(self)
    }

    fn content(&mut self, content: &str, raw: bool) -> Result<&mut Self> {
        notification_mut(self, "content")?.content(content, raw);
        Ok(self)
    }

    fn action(&mut self, text: &str, url: &str) -> Result<&mut Self> {
        let notification = notification_mut(self, "action")?;
        notification
            .context
            .insert("action_text", Value::from(text));
        notification.context.insert("action_url", Value::from(url));
        Ok(self)
    }

    fn importance(&mut self, importance: &str) -> Result<&mut Self> {
        notification_mut(self, "importance")?
            .context
            .insert("importance", Value::from(importance));
        Ok(self)
    }

    fn exception(&mut self, exception: &dyn Throwable) -> Result<&mut Self> {
        notification_mut(self, "exception")?;
        let exception = FlattenException::create_from_throwable(exception, None, PhpArray::new());
        self.flatten_exception(&exception)
    }

    fn flatten_exception(&mut self, exception: &FlattenException) -> Result<&mut Self> {
        let exception_as_string = exception.get_as_string();

        notification_mut(self, "exception")?
            .context
            .insert("exception", Value::Bool(true));
        self.add_part(DataPart::new(
            exception_as_string.as_bytes(),
            Some(b"exception.txt"),
            Some("text/plain"),
            None,
        )?);
        self.importance(IMPORTANCE_URGENT)?;

        let subject = self.get_subject();
        if subject.is_none_or(|subject| subject.is_empty() || subject == b"0") {
            self.subject(exception.get_message().as_bytes())?;
        }

        Ok(self)
    }

    fn theme(&mut self, theme: &str) -> Result<&mut Self> {
        theme.clone_into(&mut notification_mut(self, "theme")?.theme);
        Ok(self)
    }
}
