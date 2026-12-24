//! Port of Symfony\Bundle\FrameworkBundle\Controller\TemplateController.php:
//! renders a template, with optional cache headers, status and headers.
//! `__invoke()` and `templateAction()` are one method here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Controller/TemplateController.php

use php_value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::service_object::call_method;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::response::Response;

use super::abstract_controller::{Error, Result};

/// `TemplateController::class`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Controller\\TemplateController";

/// What `templateAction()` takes after the template.
#[derive(Debug, Clone)]
pub struct TemplateOptions {
    /// `$maxAge`.
    pub max_age: Option<i64>,
    /// `$sharedAge`.
    pub shared_age: Option<i64>,
    /// `$private`.
    pub private: Option<bool>,
    /// `$context`.
    pub context: PhpArray,
    /// `$statusCode`.
    pub status_code: i64,
    /// `$headers`: name, then a string or a list of strings.
    pub headers: PhpArray,
}

impl Default for TemplateOptions {
    fn default() -> Self {
        Self {
            max_age: None,
            shared_age: None,
            private: None,
            context: PhpArray::new(),
            status_code: 200,
            headers: PhpArray::new(),
        }
    }
}

/// `TemplateController`: the `twig` service, if any.
#[derive(Debug, Clone, Default)]
pub struct TemplateController {
    twig: Option<Value>,
}

/// A header value of `$headers`.
fn header_values(value: &Value) -> HeaderValues {
    match value {
        Value::Array(values) => {
            HeaderValues::Many(values.values().map(Value::to_php_string).collect())
        }
        Value::Null => HeaderValues::One(None),
        value => HeaderValues::One(value.to_php_string()),
    }
}

impl TemplateController {
    /// `new TemplateController($twig)`.
    #[must_use]
    pub const fn new(twig: Option<Value>) -> Self {
        Self { twig }
    }

    /// `templateAction($template, ...)` and `__invoke()`.
    ///
    /// # Errors
    ///
    /// `\LogicException` without Twig; what Twig throws.
    pub fn template_action(&self, template: &str, options: TemplateOptions) -> Result<Response> {
        let Some(twig) = &self.twig else {
            return Err(Error::Logic("You cannot use the TemplateController if the Twig Bundle is not available. Try running \"composer require symfony/twig-bundle\".".to_owned()));
        };

        let content = call_method(
            twig,
            "render",
            &[
                Value::String(PhpString::from(template)),
                Value::Array(options.context),
            ],
        )?;
        let mut response = Response::new(
            Some(content.to_php_string().unwrap_or_default()),
            options.status_code,
            ResponseHeaderBag::empty(),
        )?;

        if let Some(max_age) = options.max_age.filter(|age| *age != 0) {
            response.set_max_age(max_age)?;
        }

        if let Some(shared_age) = options.shared_age {
            response.set_shared_max_age(shared_age)?;
        }

        if options.private == Some(true) {
            response.set_private()?;
        } else if options.private == Some(false)
            || (options.private.is_none()
                && (options.max_age.is_some() || options.shared_age.is_some()))
        {
            response.set_public()?;
        }

        for (key, value) in options.headers.iter() {
            response
                .headers_mut()
                .set(&key.bytes(), header_values(value), true)?;
        }

        Ok(response)
    }
}
