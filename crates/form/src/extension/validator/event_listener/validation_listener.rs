//! Port of Symfony\Component\Form\Extension\Validator\EventListener\ValidationListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Validator/EventListener/ValidationListener.php

use std::fmt;
use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_validator::validator::ValidatorInterface;

use crate::button::Button;
use crate::exception::Error;
use crate::extension::validator::constraints::Form;
use crate::extension::validator::violation_mapper::ViolationMapperInterface;
use crate::form_event::{FormEvent, Kind, from_throwable};
use crate::form_events;
use crate::form_interface::{FormRef, form_object};

/// `ValidationListener`: validates a submitted root form and maps the
/// violations onto its fields.
pub struct ValidationListener {
    validator: Arc<dyn ValidatorInterface>,
    violation_mapper: Arc<dyn ViolationMapperInterface>,
}

impl fmt::Debug for ValidationListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ValidationListener").finish_non_exhaustive()
    }
}

impl ValidationListener {
    /// `ValidationListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Validator\\EventListener\\ValidationListener";

    /// `new ValidationListener($validator, $violationMapper)`. Declares
    /// the `Form` class, which PHP's autoloader gives the validator.
    pub fn new(
        validator: Arc<dyn ValidatorInterface>,
        violation_mapper: Arc<dyn ViolationMapperInterface>,
    ) -> Self {
        crate::extension::validator::validator_extension::register_classes();
        Self {
            validator,
            violation_mapper,
        }
    }

    /// `validateForm($event)`.
    ///
    /// # Errors
    ///
    /// What the validator or the violation mapper throws.
    pub fn validate_form(&self, event: &FormEvent) -> Result<(), Error> {
        let form = event.get_form();

        if form.is_root() {
            // The form groups are validated by the FormValidator: no
            // groups here.
            let violations = self
                .validator
                .validate(&form_object(form), None, None)
                .map_err(|e| Error::php(e.to_thrown()))?;
            for violation in violations.iter() {
                // Allow the "invalid" constraint to be put onto
                // non-synchronized forms.
                let allow_non_synchronized = violation
                    .get_constraint()
                    .is_some_and(|constraint| constraint.downcast_ref::<Form>().is_some())
                    && violation.get_code() == Some(Form::NOT_SYNCHRONIZED_ERROR);

                self.violation_mapper
                    .map_violation(violation, form, allow_non_synchronized)?;
            }

            dispatch_post_validate_event(form)?;
        }
        Ok(())
    }
}

/// `dispatchPostValidateEvent($form)`.
///
/// Each form has its own event dispatcher, so listeners on nested forms
/// can only be found by visiting every node of the tree.
fn dispatch_post_validate_event(form: &FormRef) -> Result<(), Error> {
    if form.as_any().is::<Button>() || !form.is_submitted() {
        return Ok(());
    }

    for (_, child) in form.all() {
        dispatch_post_validate_event(&child)?;
    }

    let dispatcher = form.get_config().get_event_dispatcher()?;

    if dispatcher.has_listeners(Some(form_events::POST_VALIDATE)) {
        let mut event = FormEvent::new(Kind::PostValidate, Arc::clone(form), form.get_data()?);
        dispatcher
            .dispatch(&mut event, Some(form_events::POST_VALIDATE))
            .map_err(from_throwable)?;
    }
    Ok(())
}

impl Callable for ValidationListener {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if method != "validateForm" {
            return Err(UndefinedMethod::error(self.class(), method));
        }
        match event.downcast_mut::<FormEvent>() {
            Some(event) => self
                .validate_form(event)
                .map_err(|e| Box::new(e) as Throwable),
            None => Ok(()),
        }
    }
}

impl EventSubscriber for ValidationListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            form_events::POST_SUBMIT,
            Subscription::Method("validateForm"),
        )]
    }
}
