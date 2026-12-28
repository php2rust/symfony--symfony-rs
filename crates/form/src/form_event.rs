//! Port of Symfony\Component\Form\FormEvent.php and the classes of
//! Event/*.php: one struct, whose [`Kind`] is the event class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormEvent.php Event/PostValidateEvent.php Event/PreSetDataEvent.php Event/PostSetDataEvent.php Event/PreSubmitEvent.php Event/SubmitEvent.php Event/PostSubmitEvent.php

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher::{EventObject, Listener, Throwable};

use crate::exception::{Class, Error};
use crate::form_interface::FormRef;

/// The event class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `FormEvent` itself.
    Form,
    /// `PreSetDataEvent`.
    PreSetData,
    /// `PostSetDataEvent`: the data cannot change.
    PostSetData,
    /// `PreSubmitEvent`.
    PreSubmit,
    /// `SubmitEvent`.
    Submit,
    /// `PostSubmitEvent`: the data cannot change.
    PostSubmit,
    /// `PostValidateEvent`: the data cannot change.
    PostValidate,
}

impl Kind {
    /// The class name.
    pub const fn class(self) -> &'static str {
        match self {
            Self::Form => "Symfony\\Component\\Form\\FormEvent",
            Self::PreSetData => "Symfony\\Component\\Form\\Event\\PreSetDataEvent",
            Self::PostSetData => "Symfony\\Component\\Form\\Event\\PostSetDataEvent",
            Self::PreSubmit => "Symfony\\Component\\Form\\Event\\PreSubmitEvent",
            Self::Submit => "Symfony\\Component\\Form\\Event\\SubmitEvent",
            Self::PostSubmit => "Symfony\\Component\\Form\\Event\\PostSubmitEvent",
            Self::PostValidate => "Symfony\\Component\\Form\\Event\\PostValidateEvent",
        }
    }
}

/// `FormEvent`: the form and its data, which listeners may change.
pub struct FormEvent {
    kind: Kind,
    form: FormRef,
    data: Value,
    stopped: bool,
}

impl std::fmt::Debug for FormEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormEvent")
            .field("kind", &self.kind)
            .field("form", &self.form.get_name())
            .field("data", &self.data)
            .finish_non_exhaustive()
    }
}

impl FormEvent {
    /// `new FormEvent($form, $data)` of the class `kind`.
    pub fn new(kind: Kind, form: FormRef, data: Value) -> Self {
        Self {
            kind,
            form,
            data,
            stopped: false,
        }
    }

    /// The event class.
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// `getForm()`.
    pub fn get_form(&self) -> &FormRef {
        &self.form
    }

    /// `getData()`.
    pub const fn get_data(&self) -> &Value {
        &self.data
    }

    /// `setData($data)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` for the post-set-data, post-submit and
    /// post-validate events.
    pub fn set_data(&mut self, data: Value) -> Result<(), Error> {
        let event = match self.kind {
            Kind::PostSetData => ("form.post_set_data", "form.pre_set_data"),
            Kind::PostSubmit => ("form.post_submit", "form.pre_submit\" or \"form.submit"),
            Kind::PostValidate => ("form.post_validate", "form.pre_submit\" or \"form.submit"),
            _ => {
                self.data = data;
                return Ok(());
            }
        };
        Err(Error::new(
            Class::BadMethodCall,
            format!(
                "Form data cannot be changed during \"{}\", you should use \"{}\" instead.",
                event.0, event.1
            ),
        ))
    }

    /// `stopPropagation()`.
    pub fn stop_propagation(&mut self) {
        self.stopped = true;
    }
}

impl EventObject for FormEvent {
    fn class(&self) -> &'static str {
        self.kind.class()
    }

    fn is_propagation_stopped(&self) -> bool {
        self.stopped
    }
}

/// A listener that takes a form event: `function (FormEvent $event) {}`.
/// Its errors come back from `dispatch()` as this component's errors.
pub fn listener(
    f: impl Fn(&mut FormEvent) -> Result<(), Error> + Send + Sync + 'static,
) -> Listener {
    Listener::closure(move |event, _, _| match event.downcast_mut::<FormEvent>() {
        Some(event) => f(event).map_err(|error| Box::new(error) as Throwable),
        None => Ok(()),
    })
}

/// A dispatch error as this component's error.
pub fn from_throwable(error: Throwable) -> Error {
    match error.downcast::<Error>() {
        Ok(error) => *error,
        Err(error) => Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "Error",
            error.to_string(),
            0,
        )),
    }
}
