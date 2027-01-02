//! Port of Symfony\Bridge\Twig\Extension\LogoutUrlExtension.php: the
//! `logout_url()`, `logout_path()`, `logout_form()` and `logout_button()`
//! functions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/LogoutUrlExtension.php

pub mod definition;

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_kernel::exception::{Throwable, to_thrown};
use symfony_security_http::logout::LogoutUrlGenerator;
use symfony_security_http::util::UrlForm;
use twig::error::Error;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{Environment, TwigCallable, named_functions};

use super::attribute_declarations::{Declaration, class_metadata};
use super::post_form_renderer::{self, PostFormRenderer};
use crate::php;

/// `final class LogoutUrlExtension extends AbstractExtension`.
pub struct LogoutUrlExtension {
    generator: Arc<LogoutUrlGenerator>,
    csrf_field_attr: PhpArray,
}

impl std::fmt::Debug for LogoutUrlExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogoutUrlExtension").finish_non_exhaustive()
    }
}

impl LogoutUrlExtension {
    /// `Symfony\Bridge\Twig\Extension\LogoutUrlExtension`.
    pub const CLASS: &str = definition::CLASS;

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::logout_url_extension",
            crate::extension::logout_url_extension,
            [logout_url, logout_path, logout_form, logout_button]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(LogoutUrlExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &definition::functions(),
            &[
                ("getLogoutPath", Declaration::Function("logout_path")),
                ("getLogoutUrl", Declaration::Function("logout_url")),
                ("getLogoutForm", Declaration::Function("logout_form")),
                (
                    "renderLogoutButton",
                    Declaration::HtmlFunction("logout_button"),
                ),
            ],
        )
    }

    /// `new LogoutUrlExtension($generator)`.
    #[must_use]
    pub fn new(generator: Arc<LogoutUrlGenerator>) -> Self {
        Self {
            generator,
            csrf_field_attr: PhpArray::new(),
        }
    }

    /// The constructor's `$csrfFieldAttr`: the HTML attributes of the
    /// hidden field that contains the CSRF token.
    #[must_use]
    pub fn with_csrf_field_attr(mut self, csrf_field_attr: PhpArray) -> Self {
        self.csrf_field_attr = csrf_field_attr;
        self
    }

    /// `getLogoutPath($key)`: the relative logout URL for the firewall.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_logout_path(&self, key: Option<&str>) -> Result<PhpString, Throwable> {
        self.generator.get_logout_path(key)
    }

    /// `getLogoutUrl($key)`: the absolute logout URL for the firewall.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_logout_url(&self, key: Option<&str>) -> Result<PhpString, Throwable> {
        self.generator.get_logout_url(key)
    }

    /// `getLogoutForm($key)`: the action and the hidden fields of a form
    /// triggering the logout.
    ///
    /// # Errors
    ///
    /// What the generator throws.
    pub fn get_logout_form(&self, key: Option<&str>) -> Result<UrlForm, Throwable> {
        self.generator.get_logout_form(key)
    }

    /// `renderLogoutButton($env, $label, $key, $attr, $formAttr)`: a form
    /// that triggers the logout with a POST. The label is escaped unless it
    /// is a Twig `Markup`.
    ///
    /// # Errors
    ///
    /// What the generator and the escaper throw.
    pub fn render_logout_button(
        &self,
        env: &Environment,
        label: &Value,
        key: Option<&str>,
        attr: &PhpArray,
        form_attr: &PhpArray,
    ) -> Result<PhpString, Error> {
        let form = self
            .generator
            .get_logout_form(key)
            .map_err(|e| thrown(&e))?;
        PostFormRenderer::render(env, &form, label, attr, form_attr, &self.csrf_field_attr)
    }
}

impl Extension for LogoutUrlExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn functions(&self) -> Vec<TwigCallable> {
        definition::functions()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// What PHP throws, as the template's exception.
fn thrown(e: &Throwable) -> Error {
    Error::from(to_thrown(e.as_ref()))
}

/// The `?string $key` parameter.
fn key(value: Option<&Value>, method: &str, position: usize) -> Result<Option<String>, Error> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value) => php::string(value, method, position, "key")
            .map(|key| Some(String::from_utf8_lossy(key.as_bytes()).into_owned())),
    }
}

fn with_extension(call: &Call<'_>, f: impl FnOnce(&LogoutUrlExtension) -> R) -> R {
    let extension =
        crate::service::extension_of::<LogoutUrlExtension>(call.env, LogoutUrlExtension::CLASS)?;
    let extension = &*extension;
    f(extension)
}

/// The `logout_url(key)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn logout_url(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutUrl";
    let key = key(arguments.first(), METHOD, 1)?;
    with_extension(call, |extension| {
        extension
            .get_logout_url(key.as_deref())
            .map(Value::String)
            .map_err(|e| thrown(&e))
    })
}

/// The `logout_path(key)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn logout_path(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutPath";
    let key = key(arguments.first(), METHOD, 1)?;
    with_extension(call, |extension| {
        extension
            .get_logout_path(key.as_deref())
            .map(Value::String)
            .map_err(|e| thrown(&e))
    })
}

/// The `logout_form(key)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn logout_form(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutForm";
    let key = key(arguments.first(), METHOD, 1)?;
    with_extension(call, |extension| {
        extension
            .get_logout_form(key.as_deref())
            .map(|form| Value::Array(form.to_array()))
            .map_err(|e| thrown(&e))
    })
}

/// The `logout_button(label, key, attr, form_attr)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn logout_button(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::renderLogoutButton";
    let label = post_form_renderer::label(arguments.first(), "Log out", METHOD, 2)?;
    let key = key(arguments.get(1), METHOD, 3)?;
    let attr = post_form_renderer::attributes(arguments.get(2), METHOD, 4, "attr")?;
    let form_attr = post_form_renderer::attributes(arguments.get(3), METHOD, 5, "formAttr")?;
    with_extension(call, |extension| {
        extension
            .render_logout_button(call.env, &label, key.as_deref(), &attr, &form_attr)
            .map(Value::String)
    })
}
