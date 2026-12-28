//! Port of Symfony\Component\Mailer\RemoteTemplateEmail.php: an `Email`
//! that the mail provider renders from a template hosted on its side.
//!
//! [`RemoteTemplateEmail::create`] makes the `Email`; the methods that
//! the PHP class adds are [`RemoteTemplateEmailExt`]'s, on any `Email`.
//! `unserialize()` reads the class once [`register`] was called, which
//! `create()` does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer RemoteTemplateEmail.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_mime::header::Headers;
use symfony_mime::part::{Part, TextPart};
use symfony_mime::{Class, Email, EmailSubclass, Error, Result};

use crate::remote_template::RemoteTemplate;

/// The state of a `RemoteTemplateEmail`. Only the transports that support
/// remote templates (`RemoteTemplateTransportInterface`) send such an
/// e-mail; the others refuse it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RemoteTemplateEmail {
    template: Option<RemoteTemplate>,
}

impl RemoteTemplateEmail {
    /// `RemoteTemplateEmail::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\RemoteTemplateEmail";

    /// `new RemoteTemplateEmail($headers, $body)`.
    pub fn create(headers: Option<Headers>, body: Option<Part>) -> Email {
        register();
        Email::new(headers, body).with_subclass(Box::new(Self::default()))
    }

    /// `__unserialize($data)`: the state, and the data of
    /// `parent::__unserialize()`.
    fn read(data: &PhpArray) -> Result<(Self, PhpArray)> {
        let template = match data.get(&Key::Int(0)) {
            None | Some(Value::Null) => None,
            Some(Value::Object(object)) if object.downcast_ref::<RemoteTemplate>().is_some() => {
                object.downcast_ref::<RemoteTemplate>().cloned()
            }
            Some(_) => {
                return Err(Error::new(
                    Class::BadMethodCall,
                    format!("Cannot unserialize {}", Self::CLASS),
                ));
            }
        };
        let parent = match data.get(&Key::Int(1)) {
            Some(Value::Array(parent)) => parent.clone(),
            other => {
                return Err(Error::new(
                    Class::Type,
                    format!(
                        "{}::__unserialize(): Argument #1 ($data) must be of type array, {} given",
                        Email::CLASS,
                        other.map_or_else(|| "null".to_owned(), Value::value_name)
                    ),
                ));
            }
        };
        Ok((Self { template }, parent))
    }
}

/// Makes symfony-mime's `unserialize()` read `RemoteTemplateEmail`
/// objects.
pub fn register() {
    symfony_mime::serialization::register_object_class(
        RemoteTemplate::CLASS,
        RemoteTemplate::from_properties,
    );
    symfony_mime::serialization::register_email_subclass(RemoteTemplateEmail::CLASS, |data| {
        let (state, email_data) = RemoteTemplateEmail::read(data)?;
        Ok((Box::new(state), email_data))
    });
}

/// The methods that `RemoteTemplateEmail` adds to `Email`.
pub trait RemoteTemplateEmailExt {
    /// `template($template, $variables)`; `None` takes the template away.
    ///
    /// # Errors
    ///
    /// PHP's `Error` for an e-mail of another class.
    fn remote_template(&mut self, template: Option<&str>, variables: PhpArray)
    -> Result<&mut Self>;

    /// `getRemoteTemplate()`; `None` also for an e-mail of another class.
    fn get_remote_template(&self) -> Option<&RemoteTemplate>;
}

impl RemoteTemplateEmailExt for Email {
    fn remote_template(
        &mut self,
        template: Option<&str>,
        variables: PhpArray,
    ) -> Result<&mut Self> {
        let class = self.class();
        let Some(state) = self.subclass_of_mut::<RemoteTemplateEmail>() else {
            return Err(Error::new(
                Class::PhpError,
                format!("Call to undefined method {class}::template()"),
            ));
        };
        state.template = template.map(|template| RemoteTemplate::new(template, variables));
        Ok(self)
    }

    fn get_remote_template(&self) -> Option<&RemoteTemplate> {
        self.subclass_of::<RemoteTemplateEmail>()?.template.as_ref()
    }
}

impl EmailSubclass for RemoteTemplateEmail {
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

    fn body(&self) -> Option<Part> {
        let template = self.template.as_ref()?;
        let text = TextPart::new(
            format!(
                "This email is rendered by the mail provider from its \"{}\" template.",
                template.get_reference()
            ),
            Some("utf-8"),
            "plain",
            None,
        );
        text.ok().map(Part::from)
    }

    fn ensure_body_valid(&self, email: &Email) -> Option<Result<()>> {
        self.template.as_ref()?;
        if email.get_text_body().is_some() || email.get_html_body().is_some() {
            return Some(Err(Error::new(
                Class::Logic,
                "An email using a remote template cannot have a text or an HTML part; its body is rendered by the mail provider.",
            )));
        }
        Some(Ok(()))
    }

    fn serialize(&self, email_data: PhpArray) -> Result<PhpArray> {
        Ok(PhpArray::list([
            self.template.clone().map_or(Value::Null, Value::new_object),
            Value::Array(email_data),
        ]))
    }
}
