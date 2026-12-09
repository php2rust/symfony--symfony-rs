//! Port of Symfony\Bridge\Twig\Extension\HttpFoundationExtension.php: the
//! `absolute_url()` and `relative_path()` functions, from `HttpFoundation`'s
//! `UrlHelper`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/HttpFoundationExtension.php

use std::any::Any;

use php_value::{PhpString, Value};
use symfony_http_foundation::exception::Error as HttpError;
use symfony_http_foundation::url_helper::UrlHelper;
use twig::TwigCallable;
use twig::error::Error;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;

use crate::php;

/// `Symfony\Bridge\Twig\Extension\HttpFoundationExtension`.
#[derive(Debug)]
pub struct HttpFoundationExtension {
    url_helper: UrlHelper,
}

/// An `HttpFoundation` exception, thrown on through the template.
pub(crate) fn http_error(error: &HttpError) -> Error {
    Error::exception(error.class().name(), error.message().as_bytes())
}

impl HttpFoundationExtension {
    /// `Symfony\Bridge\Twig\Extension\HttpFoundationExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension";

    /// `new HttpFoundationExtension($urlHelper)`.
    #[must_use]
    pub const fn new(url_helper: UrlHelper) -> Self {
        Self { url_helper }
    }

    /// `generateAbsoluteUrl($path)`: the absolute URL of an absolute or
    /// relative path; the path as is without a request or a context.
    pub fn generate_absolute_url(&self, path: &[u8]) -> Result<PhpString, Error> {
        self.url_helper
            .get_absolute_url(path)
            .map_err(|e| http_error(&e))
    }

    /// `generateRelativePath($path)`: the path relative to the current
    /// request; the path as is without a request.
    pub fn generate_relative_path(&self, path: &[u8]) -> Result<PhpString, Error> {
        self.url_helper
            .get_relative_path(path)
            .map_err(|e| http_error(&e))
    }
}

impl Extension for HttpFoundationExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function(
                "absolute_url",
                Some("Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension::generateAbsoluteUrl"),
            )
            .rust(
                "::symfony_twig_bridge::extension::http_foundation_extension::absolute_url",
                vec![Parameter::required("path")],
            ),
            TwigCallable::function(
                "relative_path",
                Some("Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension::generateRelativePath"),
            )
            .rust(
                "::symfony_twig_bridge::extension::http_foundation_extension::relative_path",
                vec![Parameter::required("path")],
            ),
        ]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

fn with_extension(
    call: &Call<'_>,
    arguments: &[Value],
    method: &str,
    f: impl FnOnce(&HttpFoundationExtension, &[u8]) -> Result<PhpString, Error>,
) -> R {
    let extension = call.env.extension(HttpFoundationExtension::CLASS)?;
    let extension = extension
        .as_any()
        .and_then(|any| any.downcast_ref::<HttpFoundationExtension>())
        .ok_or_else(|| {
            Error::logic(format!(
                "The \"{}\" extension is not this port's.",
                HttpFoundationExtension::CLASS
            ))
        })?;
    let path = php::string(arguments.first().unwrap_or(&Value::Null), method, 1, "path")?;
    Ok(Value::String(f(extension, path.as_bytes())?))
}

/// The `absolute_url(path)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn absolute_url(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(
        call,
        &arguments,
        "Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension::generateAbsoluteUrl",
        HttpFoundationExtension::generate_absolute_url,
    )
}

/// The `relative_path(path)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn relative_path(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(
        call,
        &arguments,
        "Symfony\\Bridge\\Twig\\Extension\\HttpFoundationExtension::generateRelativePath",
        HttpFoundationExtension::generate_relative_path,
    )
}
