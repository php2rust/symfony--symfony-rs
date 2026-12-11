//! Port of Symfony\Component\Form\Extension\Csrf\EventListener\CsrfValidationListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Csrf/EventListener/CsrfValidationListener.php

use std::fmt;
use std::sync::Arc;

use php_value::{Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, EventSubscriber, Subscription, Throwable,
    UndefinedMethod,
};
use symfony_security_csrf::exception::Error as CsrfError;
use symfony_security_csrf::values::token_value;
use symfony_security_csrf::{CsrfToken, CsrfTokenManagerRef};
use symfony_translation_contracts::TranslatorInterface;

use crate::exception::Error;
use crate::form_error::FormError;
use crate::form_event::FormEvent;
use crate::form_events;
use crate::util::server_params::ServerParams;

/// `CsrfValidationListener`: checks the CSRF token of a submitted root
/// form and removes the token from the submitted data.
pub struct CsrfValidationListener {
    field_name: String,
    token_manager: CsrfTokenManagerRef,
    token_id: String,
    error_message: String,
    translator: Option<Arc<dyn TranslatorInterface>>,
    translation_domain: Option<String>,
    server_params: ServerParams,
}

impl fmt::Debug for CsrfValidationListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CsrfValidationListener")
            .field("field_name", &self.field_name)
            .field("token_id", &self.token_id)
            .finish_non_exhaustive()
    }
}

/// A token manager error as a form error.
pub(crate) fn csrf_error(error: &CsrfError) -> Error {
    Error::php(Thrown::new(error.class_name(), error.message(), 0))
}

impl CsrfValidationListener {
    /// `CsrfValidationListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\Csrf\\EventListener\\CsrfValidationListener";

    /// `new CsrfValidationListener($fieldName, $tokenManager, $tokenId,
    /// $errorMessage, $translator, $translationDomain, $serverParams)`.
    pub fn new(
        field_name: impl Into<String>,
        token_manager: CsrfTokenManagerRef,
        token_id: impl Into<String>,
        error_message: impl Into<String>,
        translator: Option<Arc<dyn TranslatorInterface>>,
        translation_domain: Option<&str>,
        server_params: Option<ServerParams>,
    ) -> Self {
        Self {
            field_name: field_name.into(),
            token_manager,
            token_id: token_id.into(),
            error_message: error_message.into(),
            translator,
            translation_domain: translation_domain.map(str::to_owned),
            server_params: server_params.unwrap_or_else(|| ServerParams::new(None)),
        }
    }

    /// `preSubmit()`.
    pub fn pre_submit(&self, event: &mut FormEvent) -> Result<(), Error> {
        let form = Arc::clone(event.get_form());
        let config = form.get_config();
        let post_request_size_exceeded =
            config.get_method()? == "POST" && self.server_params.has_post_max_size_been_exceeded();

        if form.is_root()
            && config.get_option("compound", Value::Null).is_truthy()
            && !post_request_size_exceeded
        {
            let data = event.get_data().clone();
            let field = Key::from(self.field_name.as_str());

            let csrf_value = match &data {
                Value::Array(array) => match array.get(&field) {
                    Some(Value::String(value)) => Some(value.to_string_lossy().into_owned()),
                    _ => None,
                },
                _ => None,
            };
            let csrf_token = CsrfToken::new(self.token_id.as_str(), csrf_value.as_deref());

            let valid = match csrf_value {
                None => false,
                Some(_) => self
                    .token_manager
                    .is_token_valid(&csrf_token)
                    .map_err(|e| csrf_error(&e))?,
            };
            if !valid {
                let mut error_message = self.error_message.clone();

                if let Some(translator) = &self.translator {
                    error_message = translator
                        .trans(
                            Some(error_message.as_bytes()),
                            &PhpArray::new(),
                            self.translation_domain.as_deref(),
                            None,
                        )
                        .map_err(Error::php)?
                        .to_string_lossy()
                        .into_owned();
                }

                form.add_error(FormError::new(
                    error_message.as_str(),
                    Some(&error_message),
                    PhpArray::new(),
                    None,
                    token_value(csrf_token),
                ))?;
            }

            if let Value::Array(mut array) = data {
                array.remove(&field);
                event.set_data(Value::Array(array))?;
            }
        }
        Ok(())
    }
}

impl Callable for CsrfValidationListener {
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
        if method != "preSubmit" {
            return Err(UndefinedMethod::error(self.class(), method));
        }
        match event.downcast_mut::<FormEvent>() {
            Some(event) => self.pre_submit(event).map_err(|e| Box::new(e) as Throwable),
            None => Ok(()),
        }
    }
}

impl EventSubscriber for CsrfValidationListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(form_events::PRE_SUBMIT, Subscription::Method("preSubmit"))]
    }
}
