//! Port of Symfony\Bridge\Twig\Mime\TemplatedEmail.php: an `Email` with
//! a text and an HTML template, a locale and a context.
//!
//! [`TemplatedEmail::create`] makes the `Email`; the methods of the PHP
//! class are [`TemplatedEmailExt`]'s, on any `Email`: on an e-mail of
//! another class they throw PHP's `Error` for an undefined method. A
//! `NotificationEmail` is a `TemplatedEmail` with a [`Notification`] state
//! (`super::notification_email`), whose overrides these methods apply.
//!
//! `serialize()` and `unserialize()` write and read upstream's
//! `__serialize()` arrays ([`register`] makes symfony-mime read them).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Mime/TemplatedEmail.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_mime::header::Headers;
use symfony_mime::part::Part;
use symfony_mime::{Class, Email, EmailSubclass, Error, Result};
use symfony_serializer::mime::{DeclaredProperty, EmailSubclassClass, PropertyValues};

use super::notification_email::{self, Notification};

/// The state of a `TemplatedEmail`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TemplatedEmail {
    html_template: Option<String>,
    text_template: Option<String>,
    locale: Option<String>,
    context: PhpArray,
    /// The state a `NotificationEmail` adds.
    pub(super) notification: Option<Notification>,
}

impl TemplatedEmail {
    /// `Symfony\Bridge\Twig\Mime\TemplatedEmail`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Twig\\Mime\\TemplatedEmail";

    /// `new TemplatedEmail($headers, $body)`.
    pub fn create(headers: Option<Headers>, body: Option<Part>) -> Email {
        Email::new(headers, body).with_subclass(Box::new(Self::default()))
    }

    /// `isRendered()`.
    pub fn is_rendered(&self) -> bool {
        match &self.notification {
            Some(notification) => notification.rendered,
            None => self.html_template.is_none() && self.text_template.is_none(),
        }
    }

    /// `getTextTemplate()`.
    pub fn text_template(&self) -> Option<String> {
        match &self.notification {
            Some(notification) => Some(notification.template(self.text_template.as_deref(), "txt")),
            None => self.text_template.clone(),
        }
    }

    /// `getHtmlTemplate()`.
    pub fn html_template(&self) -> Option<String> {
        match &self.notification {
            Some(notification) => {
                Some(notification.template(self.html_template.as_deref(), "html"))
            }
            None => self.html_template.clone(),
        }
    }

    /// `getContext()`.
    pub fn context(&self) -> PhpArray {
        match &self.notification {
            Some(notification) => super::array_merge(&[&notification.context, &self.context]),
            None => self.context.clone(),
        }
    }

    /// `context($context)`.
    pub(super) fn set_context(&mut self, context: PhpArray) {
        match &mut self.notification {
            Some(notification) => self.context = notification.set_context(&context),
            None => self.context = context,
        }
    }

    /// `markAsRendered()`.
    fn mark_as_rendered(&mut self) {
        self.text_template = None;
        self.html_template = None;
        self.context = PhpArray::new();
        if let Some(notification) = &mut self.notification {
            notification.rendered = true;
        }
    }

    /// `TemplatedEmail::__serialize()`, around `email_data`.
    fn templated_data(&self, email_data: PhpArray) -> PhpArray {
        let string = |value: &Option<String>| value.as_deref().map_or(Value::Null, Value::from);
        PhpArray::list([
            string(&self.html_template),
            string(&self.text_template),
            Value::Array(self.context.clone()),
            Value::Array(email_data),
            string(&self.locale),
        ])
    }

    /// `TemplatedEmail::__unserialize($data)`: the state, and the data of
    /// `parent::__unserialize()`.
    ///
    /// # Errors
    ///
    /// The `BadMethodCallException` of a `Stringable` template or locale,
    /// the `TypeError` of a value its property cannot hold.
    pub(super) fn read(data: &PhpArray) -> Result<(Self, PhpArray)> {
        let get = |i: i64| data.get(&Key::Int(i));
        if [0, 1, 4]
            .into_iter()
            .any(|i| matches!(get(i), Some(Value::Object(o)) if o.is_stringable()))
        {
            return Err(Error::new(
                Class::BadMethodCall,
                format!("Cannot unserialize {}", Self::CLASS),
            ));
        }
        let html_template = nullable_string(get(0), Self::CLASS, "htmlTemplate")?;
        let text_template = nullable_string(get(1), Self::CLASS, "textTemplate")?;
        let context = array(get(2), Self::CLASS, "context")?;
        let parent_data = argument_array(get(3), Email::CLASS)?;
        let locale = nullable_string(get(4), Self::CLASS, "locale")?;
        Ok((
            Self {
                html_template,
                text_template,
                locale,
                context,
                notification: None,
            },
            parent_data,
        ))
    }
}

/// PHP's `TypeError` of a typed property.
pub(super) fn property_type_error(
    class: &str,
    property: &str,
    ty: &str,
    value: Option<&Value>,
) -> Error {
    let given = value.map_or_else(|| "null".to_owned(), Value::value_name);
    Error::new(
        Class::Type,
        format!("Cannot assign {given} to property {class}::${property} of type {ty}"),
    )
}

/// A `?string` property assigned `value` (PHP's coercive mode: a scalar
/// becomes a string).
pub(super) fn nullable_string(
    value: Option<&Value>,
    class: &str,
    property: &str,
) -> Result<Option<String>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(scalar @ (Value::String(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_))) => {
            Ok(scalar
                .to_php_string()
                .map(|s| s.to_string_lossy().into_owned()))
        }
        other => Err(property_type_error(class, property, "?string", other)),
    }
}

/// An `array` property assigned `value`.
pub(super) fn array(value: Option<&Value>, class: &str, property: &str) -> Result<PhpArray> {
    match value {
        Some(Value::Array(array)) => Ok(array.clone()),
        other => Err(property_type_error(class, property, "array", other)),
    }
}

/// The `array $data` argument of `$class::__unserialize()`.
pub(super) fn argument_array(value: Option<&Value>, class: &str) -> Result<PhpArray> {
    match value {
        Some(Value::Array(array)) => Ok(array.clone()),
        other => Err(Error::new(
            Class::Type,
            format!(
                "{class}::__unserialize(): Argument #1 ($data) must be of type array, {} given",
                other.map_or_else(|| "null".to_owned(), Value::value_name)
            ),
        )),
    }
}

/// The `TemplatedEmail` class for symfony/serializer's
/// `MimeMessageNormalizer`: its private properties.
pub const SERIALIZER_CLASS: EmailSubclassClass = EmailSubclassClass {
    class: TemplatedEmail::CLASS,
    properties: serializer_properties,
    write: serializer_write,
    read: serializer_read,
};

/// `private ?string $htmlTemplate = null; private ?string $textTemplate
/// = null; private ?string $locale = null; private array $context = [];`.
fn serializer_properties() -> Vec<DeclaredProperty> {
    vec![
        ("htmlTemplate", Some("?string"), Value::Null),
        ("textTemplate", Some("?string"), Value::Null),
        ("locale", Some("?string"), Value::Null),
        ("context", Some("array"), Value::Array(PhpArray::new())),
    ]
}

/// The property values of a `TemplatedEmail`.
fn serializer_write(email: &Email) -> std::result::Result<PropertyValues, Thrown> {
    let state =
        state(email, "__serialize").map_err(|e| Thrown::new(e.class_name(), e.message(), 0))?;
    let string = |value: &Option<String>| value.as_deref().map_or(Value::Null, Value::from);
    Ok(vec![
        ("htmlTemplate", string(&state.html_template)),
        ("textTemplate", string(&state.text_template)),
        ("locale", string(&state.locale)),
        ("context", Value::Array(state.context.clone())),
    ])
}

/// A `TemplatedEmail` with the state its properties hold.
fn serializer_read(
    email: Email,
    property: &dyn Fn(&str) -> Value,
) -> std::result::Result<Email, Thrown> {
    let string = |name: &str| match property(name) {
        Value::Null => Ok(None),
        Value::String(value) => Ok(Some(value.to_string_lossy().into_owned())),
        other => Err(Thrown::new(
            "TypeError",
            format!(
                "Cannot assign {} to property {}::${name} of type ?string",
                other.debug_type(),
                TemplatedEmail::CLASS
            ),
            0,
        )),
    };
    let context = match property("context") {
        Value::Array(context) => context,
        other => {
            return Err(Thrown::new(
                "TypeError",
                format!(
                    "Cannot assign {} to property {}::$context of type array",
                    other.debug_type(),
                    TemplatedEmail::CLASS
                ),
                0,
            ));
        }
    };
    Ok(email.with_subclass(Box::new(TemplatedEmail {
        html_template: string("htmlTemplate")?,
        text_template: string("textTemplate")?,
        locale: string("locale")?,
        context,
        notification: None,
    })))
}

/// Makes symfony-mime's `unserialize()` read `TemplatedEmail` and
/// `NotificationEmail` objects, and symfony/serializer's
/// `MimeMessageNormalizer` read and write `TemplatedEmail` objects.
pub fn register() {
    symfony_serializer::mime::register_email_subclass(SERIALIZER_CLASS);
    symfony_mime::serialization::register_email_subclass(TemplatedEmail::CLASS, |data| {
        let (state, email_data) = TemplatedEmail::read(data)?;
        Ok((Box::new(state), email_data))
    });
    symfony_mime::serialization::register_email_subclass(notification_email::CLASS, |data| {
        let (state, email_data) = notification_email::read(data)?;
        Ok((Box::new(state), email_data))
    });
}

impl EmailSubclass for TemplatedEmail {
    fn class(&self) -> &'static str {
        if self.notification.is_some() {
            notification_email::CLASS
        } else {
            Self::CLASS
        }
    }

    fn ancestry(&self) -> &'static [&'static str] {
        if self.notification.is_some() {
            &[notification_email::CLASS, Self::CLASS]
        } else {
            &[Self::CLASS]
        }
    }

    fn clone_box(&self) -> Box<dyn EmailSubclass> {
        Box::new(self.clone())
    }

    fn eq_dyn(&self, other: &dyn EmailSubclass) -> bool {
        other
            .as_any()
            .downcast_ref::<Self>()
            .is_some_and(|other| self == other)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn text_template(&self) -> Option<String> {
        Self::text_template(self)
    }

    fn html_template(&self) -> Option<String> {
        Self::html_template(self)
    }

    fn is_rendered(&self) -> bool {
        Self::is_rendered(self)
    }

    fn prepare_headers(&self, email: &Email, headers: &mut Headers) -> Result<()> {
        match &self.notification {
            Some(notification) => notification.prepare_headers(email, headers),
            None => Ok(()),
        }
    }

    fn serialize(&self, email_data: PhpArray) -> Result<PhpArray> {
        let data = self.templated_data(email_data);
        Ok(match &self.notification {
            Some(notification) => notification.data(data),
            None => data,
        })
    }
}

/// PHP's `Error` for a `TemplatedEmail` method called on another class.
fn undefined(email: &Email, method: &str) -> Error {
    Error::new(
        Class::PhpError,
        format!("Call to undefined method {}::{method}()", email.class()),
    )
}

/// The state of `email`, or the `Error` of `method`.
pub(super) fn state<'a>(email: &'a Email, method: &str) -> Result<&'a TemplatedEmail> {
    email
        .subclass_of::<TemplatedEmail>()
        .ok_or_else(|| undefined(email, method))
}

/// The state of `email` to change, or the `Error` of `method`.
pub(super) fn state_mut<'a>(email: &'a mut Email, method: &str) -> Result<&'a mut TemplatedEmail> {
    if email.subclass_of::<TemplatedEmail>().is_none() {
        return Err(undefined(email, method));
    }
    email
        .subclass_of_mut::<TemplatedEmail>()
        .ok_or_else(|| Error::new(Class::PhpError, method.to_owned()))
}

/// The methods of `TemplatedEmail`.
pub trait TemplatedEmailExt {
    /// `textTemplate($template)`.
    ///
    /// # Errors
    ///
    /// PHP's `Error` when the e-mail is not a `TemplatedEmail`; so for all
    /// the methods.
    fn text_template(&mut self, template: Option<&str>) -> Result<&mut Self>;

    /// `htmlTemplate($template)`.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn html_template(&mut self, template: Option<&str>) -> Result<&mut Self>;

    /// `locale($locale)`.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn locale(&mut self, locale: Option<&str>) -> Result<&mut Self>;

    /// `context($context)`.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn context(&mut self, context: PhpArray) -> Result<&mut Self>;

    /// `getTextTemplate()`.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn get_text_template(&self) -> Result<Option<String>>;

    /// `getHtmlTemplate()`.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn get_html_template(&self) -> Result<Option<String>>;

    /// `getLocale()`.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn get_locale(&self) -> Result<Option<String>>;

    /// `getContext()`.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn get_context(&self) -> Result<PhpArray>;

    /// `isRendered()`.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn is_rendered(&self) -> Result<bool>;

    /// `markAsRendered()`: no templates and an empty context.
    #[expect(clippy::missing_errors_doc, reason = "see text_template()")]
    fn mark_as_rendered(&mut self) -> Result<()>;
}

impl TemplatedEmailExt for Email {
    fn text_template(&mut self, template: Option<&str>) -> Result<&mut Self> {
        state_mut(self, "textTemplate")?.text_template = template.map(str::to_owned);
        Ok(self)
    }

    fn html_template(&mut self, template: Option<&str>) -> Result<&mut Self> {
        state_mut(self, "htmlTemplate")?.html_template = template.map(str::to_owned);
        Ok(self)
    }

    fn locale(&mut self, locale: Option<&str>) -> Result<&mut Self> {
        state_mut(self, "locale")?.locale = locale.map(str::to_owned);
        Ok(self)
    }

    fn context(&mut self, context: PhpArray) -> Result<&mut Self> {
        state_mut(self, "context")?.set_context(context);
        Ok(self)
    }

    fn get_text_template(&self) -> Result<Option<String>> {
        Ok(state(self, "getTextTemplate")?.text_template())
    }

    fn get_html_template(&self) -> Result<Option<String>> {
        Ok(state(self, "getHtmlTemplate")?.html_template())
    }

    fn get_locale(&self) -> Result<Option<String>> {
        Ok(state(self, "getLocale")?.locale.clone())
    }

    fn get_context(&self) -> Result<PhpArray> {
        Ok(state(self, "getContext")?.context())
    }

    fn is_rendered(&self) -> Result<bool> {
        Ok(state(self, "isRendered")?.is_rendered())
    }

    fn mark_as_rendered(&mut self) -> Result<()> {
        state_mut(self, "markAsRendered")?.mark_as_rendered();
        Ok(())
    }
}
