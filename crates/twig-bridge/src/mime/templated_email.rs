//! Port of Symfony\Bridge\Twig\Mime\TemplatedEmail.php: an `Email` with
//! a text and an HTML template, a locale and a context.
//!
//! [`TemplatedEmail::create`] makes the `Email`; the methods of the PHP
//! class are [`TemplatedEmailExt`]'s, on any `Email`: on an e-mail of
//! another class they throw PHP's `Error` for an undefined method.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Mime/TemplatedEmail.php

use std::any::Any;

use php_value::PhpArray;
use symfony_mime::header::Headers;
use symfony_mime::part::Part;
use symfony_mime::{Class, Email, EmailSubclass, Error, Result};

/// The state of a `TemplatedEmail`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TemplatedEmail {
    html_template: Option<String>,
    text_template: Option<String>,
    locale: Option<String>,
    context: PhpArray,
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
        self.html_template.is_none() && self.text_template.is_none()
    }
}

impl EmailSubclass for TemplatedEmail {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn ancestry(&self) -> &'static [&'static str] {
        &[Self::CLASS]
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
        self.text_template.clone()
    }

    fn html_template(&self) -> Option<String> {
        self.html_template.clone()
    }

    fn is_rendered(&self) -> bool {
        Self::is_rendered(self)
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
fn state<'a>(email: &'a Email, method: &str) -> Result<&'a TemplatedEmail> {
    email
        .subclass_of::<TemplatedEmail>()
        .ok_or_else(|| undefined(email, method))
}

/// The state of `email` to change, or the `Error` of `method`.
fn state_mut<'a>(email: &'a mut Email, method: &str) -> Result<&'a mut TemplatedEmail> {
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
        state_mut(self, "context")?.context = context;
        Ok(self)
    }

    fn get_text_template(&self) -> Result<Option<String>> {
        Ok(state(self, "getTextTemplate")?.text_template.clone())
    }

    fn get_html_template(&self) -> Result<Option<String>> {
        Ok(state(self, "getHtmlTemplate")?.html_template.clone())
    }

    fn get_locale(&self) -> Result<Option<String>> {
        Ok(state(self, "getLocale")?.locale.clone())
    }

    fn get_context(&self) -> Result<PhpArray> {
        Ok(state(self, "getContext")?.context.clone())
    }

    fn is_rendered(&self) -> Result<bool> {
        Ok(state(self, "isRendered")?.is_rendered())
    }

    fn mark_as_rendered(&mut self) -> Result<()> {
        let state = state_mut(self, "markAsRendered")?;
        state.text_template = None;
        state.html_template = None;
        state.context = PhpArray::new();
        Ok(())
    }
}
