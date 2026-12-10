//! Port of Symfony\Component\Form\Extension\Core\EventListener\TransformationFailureListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/EventListener/TransformationFailureListener.php

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_translation_contracts::TranslatorInterface;

use crate::exception::Error;
use crate::form_error::FormError;
use crate::form_event::FormEvent;
use crate::{form_events, php};

/// `TransformationFailureListener`: a form error for a transformation
/// failure.
#[derive(Default)]
pub struct TransformationFailureListener {
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl std::fmt::Debug for TransformationFailureListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransformationFailureListener")
            .finish_non_exhaustive()
    }
}

/// `strtr($template, $parameters)`.
fn strtr(template: &[u8], parameters: &PhpArray) -> Result<Vec<u8>, Error> {
    let mut pairs = Vec::new();
    for (key, value) in parameters.iter() {
        let from = key.bytes().into_owned();
        if from.is_empty() {
            continue;
        }
        pairs.push((from, php::string_cast(value)?.as_bytes().to_vec()));
    }
    // strtr() tries the longest keys first.
    pairs.sort_by_key(|pair| std::cmp::Reverse(pair.0.len()));
    let mut result = Vec::new();
    let mut i = 0;
    'outer: while i < template.len() {
        for (from, to) in &pairs {
            if template[i..].starts_with(from) {
                result.extend_from_slice(to);
                i += from.len();
                continue 'outer;
            }
        }
        result.push(template[i]);
        i += 1;
    }
    Ok(result)
}

impl TransformationFailureListener {
    /// `new TransformationFailureListener($translator)`.
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        Self { translator }
    }

    /// `convertTransformationFailureToFormError($event)`.
    ///
    /// # Errors
    ///
    /// What reading the form or translating the message throws.
    pub fn convert_transformation_failure_to_form_error(
        &self,
        event: &mut FormEvent,
    ) -> Result<(), Error> {
        let form = event.get_form();

        let Some(failure) = form.get_transformation_failure() else {
            return Ok(());
        };
        if !form.is_valid()? {
            return Ok(());
        }

        if form.all().iter().any(|(_, child)| !child.is_synchronized()) {
            return Ok(());
        }

        let view_data = form.get_view_data()?;
        let client_data_as_string = match &view_data {
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                php::string_cast(&view_data)?
            }
            other => php_value::PhpString::from(other.debug_type()),
        };
        let config = form.get_config();
        let message_template = php::string_cast(&config.get_option(
            "invalid_message",
            Value::from("The value {{ value }} is not valid."),
        ))?;
        let mut defaults = PhpArray::new();
        defaults.insert(
            Key::from("{{ value }}"),
            Value::String(client_data_as_string),
        );
        let given =
            match config.get_option("invalid_message_parameters", Value::Array(PhpArray::new())) {
                Value::Array(parameters) => parameters,
                _ => PhpArray::new(),
            };
        let message_parameters = php::array_replace(&defaults, &[&given]);

        let message = match &self.translator {
            Some(translator) => translator
                .trans(
                    Some(message_template.as_bytes()),
                    &message_parameters,
                    None,
                    None,
                )
                .map_err(Error::php)?,
            None => {
                php_value::PhpString::from(strtr(message_template.as_bytes(), &message_parameters)?)
            }
        };

        form.add_error(FormError::new(
            message.to_string_lossy().into_owned(),
            Some(&message_template.to_string_lossy()),
            message_parameters,
            None,
            failure.to_value(),
        ));
        Ok(())
    }
}

impl Callable for TransformationFailureListener {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Extension\\Core\\EventListener\\TransformationFailureListener"
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        if method != "convertTransformationFailureToFormError" {
            return Err(UndefinedMethod::error(self.class(), method));
        }
        match event.downcast_mut::<FormEvent>() {
            Some(event) => self
                .convert_transformation_failure_to_form_error(event)
                .map_err(|e| Box::new(e) as Throwable),
            None => Ok(()),
        }
    }
}

impl EventSubscriber for TransformationFailureListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            form_events::POST_SUBMIT,
            Subscription::Prioritized("convertTransformationFailureToFormError", -1024),
        )]
    }
}
