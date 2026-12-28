//! A PHP subclass of `Email` that another library defines, such as
//! twig-bridge's `TemplatedEmail`: the [`Email`] carries its
//! state ([`Email::with_subclass`](crate::Email::with_subclass)), and its
//! class is the subclass's.
//!
//! The trait also has the `TemplatedEmail` methods that Symfony
//! components call on any e-mail they are given (mailer's
//! `AbstractTransport` refuses a templated e-mail that was not rendered).
//!
//! Upstream: none

use std::any::Any;
use std::fmt;

use php2rs_compatibility_tools::value::PhpArray;

use crate::email::Email;
use crate::exception::{Class, Error, Result};
use crate::header::Headers;
use crate::part::Part;

/// The state and the class of a PHP subclass of `Email`.
pub trait EmailSubclass: Any + Send + Sync + fmt::Debug {
    /// The PHP class.
    fn class(&self) -> &'static str;

    /// The classes and interfaces between the class and `Email`, the
    /// class first (`instanceof`).
    fn ancestry(&self) -> &'static [&'static str];

    /// `clone $email`: a copy of the state.
    fn clone_box(&self) -> Box<dyn EmailSubclass>;

    /// `assertEquals()` of the states of two e-mails.
    fn eq_dyn(&self, other: &dyn EmailSubclass) -> bool;

    /// The state, to downcast.
    fn as_any(&self) -> &dyn Any;

    /// The state, to downcast and change.
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// `getTextTemplate()` of a `TemplatedEmail`; `None` for another
    /// class.
    fn text_template(&self) -> Option<String> {
        None
    }

    /// `getHtmlTemplate()` of a `TemplatedEmail`; `None` for another
    /// class.
    fn html_template(&self) -> Option<String> {
        None
    }

    /// `isRendered()` of a `TemplatedEmail`; `true` for another class.
    fn is_rendered(&self) -> bool {
        true
    }

    /// What the subclass's `getPreparedHeaders()` changes in the headers
    /// that `Email::getPreparedHeaders()` prepared for `email`.
    ///
    /// # Errors
    ///
    /// What the subclass throws.
    fn prepare_headers(&self, email: &Email, headers: &mut Headers) -> Result<()> {
        let _ = (email, headers);
        Ok(())
    }

    /// The subclass's `getBody()`, when it is not `Email`'s.
    fn body(&self) -> Option<Part> {
        None
    }

    /// The subclass's `ensureBodyValid()` of `email`, when it is not
    /// `Email`'s.
    ///
    /// # Errors
    ///
    /// What the subclass throws.
    fn ensure_body_valid(&self, email: &Email) -> Option<Result<()>> {
        let _ = email;
        None
    }

    /// The subclass's `__serialize()`, around `email_data`, the
    /// `__serialize()` array of `Email`.
    ///
    /// # Errors
    ///
    /// [`Class::NotPorted`] for a subclass that does not serialize; what
    /// the subclass throws.
    fn serialize(&self, email_data: PhpArray) -> Result<PhpArray> {
        let _ = email_data;
        Err(Error::new(
            Class::NotPorted,
            format!("The serialization of a \"{}\" is not ported.", self.class()),
        ))
    }
}

/// The subclass's `__unserialize()`: its state, and the `__serialize()`
/// array of `Email` it gives to `parent::__unserialize()`.
pub type EmailSubclassReader = fn(&PhpArray) -> Result<(Box<dyn EmailSubclass>, PhpArray)>;
