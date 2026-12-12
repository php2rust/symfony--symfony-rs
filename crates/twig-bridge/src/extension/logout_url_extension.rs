//! Port of Symfony\Bridge\Twig\Extension\LogoutUrlExtension.php: the
//! `logout_url()` and `logout_path()` functions.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/LogoutUrlExtension.php

use std::any::Any;
use std::sync::Arc;

use php_value::{PhpString, Value};
use symfony_http_kernel::exception::{Throwable, class_of, message_of};
use symfony_security_http::logout::LogoutUrlGenerator;
use twig::TwigCallable;
use twig::error::Error;
use twig::extension::Extension;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;

use crate::php;

/// `final class LogoutUrlExtension extends AbstractExtension`.
pub struct LogoutUrlExtension {
    generator: Arc<LogoutUrlGenerator>,
}

impl std::fmt::Debug for LogoutUrlExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogoutUrlExtension").finish_non_exhaustive()
    }
}

impl LogoutUrlExtension {
    /// `Symfony\Bridge\Twig\Extension\LogoutUrlExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension";

    /// `new LogoutUrlExtension($generator)`.
    #[must_use]
    pub const fn new(generator: Arc<LogoutUrlGenerator>) -> Self {
        Self { generator }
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
}

impl Extension for LogoutUrlExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function(
                "logout_url",
                Some("Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutUrl"),
            )
            .rust(
                "::symfony_twig_bridge::extension::logout_url_extension::logout_url",
                vec![Parameter::optional_null("key")],
            ),
            TwigCallable::function(
                "logout_path",
                Some("Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutPath"),
            )
            .rust(
                "::symfony_twig_bridge::extension::logout_url_extension::logout_path",
                vec![Parameter::optional_null("key")],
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
    f: impl FnOnce(&LogoutUrlExtension, Option<&str>) -> Result<PhpString, Throwable>,
) -> R {
    let extension = call.env.extension(LogoutUrlExtension::CLASS)?;
    let extension = extension
        .as_any()
        .and_then(|any| any.downcast_ref::<LogoutUrlExtension>())
        .ok_or_else(|| {
            Error::logic(format!(
                "The \"{}\" extension is not this port's.",
                LogoutUrlExtension::CLASS
            ))
        })?;
    let key = match arguments.first() {
        None | Some(Value::Null) => None,
        Some(value) => Some(php::string(value, method, 1, "key")?),
    };
    let key = key.map(|key| String::from_utf8_lossy(key.as_bytes()).into_owned());
    f(extension, key.as_deref())
        .map(Value::String)
        .map_err(|e| Error::exception(class_of(e.as_ref()), message_of(e.as_ref()).as_bytes()))
}

/// The `logout_url(key)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn logout_url(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(
        call,
        &arguments,
        "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutUrl",
        LogoutUrlExtension::get_logout_url,
    )
}

/// The `logout_path(key)` function.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn logout_path(call: &Call<'_>, arguments: Vec<Value>) -> R {
    with_extension(
        call,
        &arguments,
        "Symfony\\Bridge\\Twig\\Extension\\LogoutUrlExtension::getLogoutPath",
        LogoutUrlExtension::get_logout_path,
    )
}
