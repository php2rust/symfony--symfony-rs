//! Port of Symfony\Component\Form\FormError.php and its subclass
//! FileUploadError.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form FormError.php FileUploadError.php

use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::exception::{Class, Error};
use crate::form_interface::{FormInterface, FormRef};

/// A shared form error: PHP passes the error object around, and
/// `setOrigin()` changes it for every holder.
pub type FormErrorRef = Arc<FormError>;

/// `FormError`: an error on a form.
#[derive(Debug)]
pub struct FormError {
    message: String,
    message_template: String,
    message_parameters: PhpArray,
    message_pluralization: Option<i64>,
    cause: Value,
    origin: Mutex<Option<Weak<dyn FormInterface>>>,
    /// The class: `FormError` or `FileUploadError`.
    class: &'static str,
}

/// `FormError::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\FormError";
/// `FileUploadError::class`.
pub const FILE_UPLOAD_ERROR: &str = "Symfony\\Component\\Form\\FileUploadError";

impl FormError {
    /// `new FormError($message, $messageTemplate, $messageParameters,
    /// $messagePluralization, $cause)`.
    pub fn new(
        message: impl Into<String>,
        message_template: Option<&str>,
        message_parameters: PhpArray,
        message_pluralization: Option<i64>,
        cause: Value,
    ) -> FormErrorRef {
        let message = message.into();
        let message_template = match message_template {
            Some(template) if !template.is_empty() && template != "0" => template.to_owned(),
            _ => message.clone(),
        };
        Arc::new(Self {
            message,
            message_template,
            message_parameters,
            message_pluralization,
            cause,
            origin: Mutex::new(None),
            class: CLASS,
        })
    }

    /// `new FileUploadError($message, $messageTemplate, $messageParameters)`.
    pub fn file_upload_error(
        message: impl Into<String>,
        message_template: Option<&str>,
        message_parameters: PhpArray,
    ) -> FormErrorRef {
        let error = Self::new(
            message,
            message_template,
            message_parameters,
            None,
            Value::Null,
        );
        Arc::new(Self {
            message: error.message.clone(),
            message_template: error.message_template.clone(),
            message_parameters: error.message_parameters.clone(),
            message_pluralization: None,
            cause: Value::Null,
            origin: Mutex::new(None),
            class: FILE_UPLOAD_ERROR,
        })
    }

    /// The class name: `FormError` or `FileUploadError`.
    pub const fn class(&self) -> &'static str {
        self.class
    }

    /// `new FormError($message)`.
    pub fn message(message: impl Into<String>) -> FormErrorRef {
        Self::new(message, None, PhpArray::new(), None, Value::Null)
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &str {
        &self.message
    }

    /// `getMessageTemplate()`.
    pub fn get_message_template(&self) -> &str {
        &self.message_template
    }

    /// `getMessageParameters()`.
    pub const fn get_message_parameters(&self) -> &PhpArray {
        &self.message_parameters
    }

    /// `getMessagePluralization()`.
    pub const fn get_message_pluralization(&self) -> Option<i64> {
        self.message_pluralization
    }

    /// `getCause()`.
    pub const fn get_cause(&self) -> &Value {
        &self.cause
    }

    /// `setOrigin($origin)`.
    ///
    /// # Errors
    ///
    /// `BadMethodCallException` when the origin is already set.
    pub fn set_origin(&self, origin: &FormRef) -> Result<(), Error> {
        let mut current = self.origin.lock().unwrap_or_else(PoisonError::into_inner);
        if current.is_some() {
            return Err(Error::new(
                Class::BadMethodCall,
                "setOrigin() must only be called once.",
            ));
        }
        *current = Some(Arc::downgrade(origin));
        Ok(())
    }

    /// `getOrigin()`.
    pub fn get_origin(&self) -> Option<FormRef> {
        self.origin
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .and_then(Weak::upgrade)
    }

    /// `null !== $error->getOrigin()`, also for an origin that is gone.
    pub fn has_origin(&self) -> bool {
        self.origin
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }
}

/// `assertEquals()` on two errors: the same message, template,
/// parameters, pluralization, cause and origin.
impl PartialEq for FormError {
    fn eq(&self, other: &Self) -> bool {
        let same_origin = match (self.get_origin(), other.get_origin()) {
            (Some(a), Some(b)) => Arc::ptr_eq(&a, &b),
            (None, None) => true,
            _ => false,
        };
        self.message == other.message
            && self.message_template == other.message_template
            && self.message_parameters == other.message_parameters
            && self.message_pluralization == other.message_pluralization
            && php2rs_compatibility_tools::value::compare::loose_equals(&self.cause, &other.cause)
            && same_origin
    }
}

/// The getters of `FormError` that templates call.
const ERROR_METHODS: [&str; 5] = [
    "getMessage",
    "getMessageTemplate",
    "getMessageParameters",
    "getMessagePluralization",
    "getCause",
];

/// A form error as a PHP object (an item of `$view->vars['errors']`).
#[derive(Debug, Clone)]
pub struct FormErrorObject(pub FormErrorRef);

impl FormErrorObject {
    /// The error as a PHP value.
    #[must_use]
    pub fn value(error: &FormErrorRef) -> Value {
        Value::new_object(Self(Arc::clone(error)))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for FormErrorObject {
    fn class(&self) -> &'static str {
        self.0.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(CLASS) || class.eq_ignore_ascii_case(self.0.class)
    }

    fn methods(&self) -> Vec<String> {
        ERROR_METHODS.iter().map(|&m| m.to_owned()).collect()
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::Thrown>> {
        let method = ERROR_METHODS
            .iter()
            .find(|m| m.eq_ignore_ascii_case(name))?;
        let error = &self.0;
        Some(Ok(match *method {
            "getMessage" => Value::from(error.get_message()),
            "getMessageTemplate" => Value::from(error.get_message_template()),
            "getMessageParameters" => Value::from(error.get_message_parameters().clone()),
            "getMessagePluralization" => error
                .get_message_pluralization()
                .map_or(Value::Null, Value::Int),
            _ => error.get_cause().clone(),
        }))
    }
}
