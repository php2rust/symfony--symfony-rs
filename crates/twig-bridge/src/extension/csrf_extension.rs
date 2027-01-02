//! Port of Symfony\Bridge\Twig\Extension\CsrfExtension.php and
//! CsrfRuntime.php: the `csrf_token` function, on the runtime that holds
//! the CSRF token manager.
//!
//! The runtime comes from the environment's runtime loaders, under
//! [`CsrfRuntime::CLASS`]. What the token manager throws is the
//! template's exception, of its class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/CsrfExtension.php Extension/CsrfRuntime.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_security_csrf::CsrfTokenManagerRef;
use twig::error::Error;
use twig::extension::Extension;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::util::callable_arguments::Parameter;
use twig::{TwigCallable, named_functions};

use crate::php;

/// `Symfony\Bridge\Twig\Extension\CsrfExtension`.
#[derive(Debug, Default)]
pub struct CsrfExtension;

const GET_CSRF_TOKEN: &str = "[Symfony\\Bridge\\Twig\\Extension\\CsrfRuntime, getCsrfToken]";

impl CsrfExtension {
    /// `Symfony\Bridge\Twig\Extension\CsrfExtension`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\CsrfExtension";
}

impl Extension for CsrfExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::csrf_extension",
            crate::extension::csrf_extension,
            [csrf_token]
        )
    }

    fn functions(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::function("csrf_token", Some(GET_CSRF_TOKEN)).rust(
                "::symfony_twig_bridge::extension::csrf_extension::csrf_token",
                vec![Parameter::required("tokenId")],
            ),
        ]
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// `Symfony\Bridge\Twig\Extension\CsrfRuntime`.
#[derive(Debug)]
pub struct CsrfRuntime {
    csrf_token_manager: CsrfTokenManagerRef,
}

impl CsrfRuntime {
    /// `Symfony\Bridge\Twig\Extension\CsrfRuntime`.
    pub const CLASS: &str = "Symfony\\Bridge\\Twig\\Extension\\CsrfRuntime";

    /// `new CsrfRuntime($csrfTokenManager)`.
    #[must_use]
    pub fn new(csrf_token_manager: CsrfTokenManagerRef) -> Self {
        Self { csrf_token_manager }
    }

    /// `getCsrfToken($tokenId)`.
    ///
    /// # Errors
    ///
    /// What the token manager throws, as the template's exception.
    pub fn get_csrf_token(&self, token_id: &str) -> Result<String, Error> {
        self.csrf_token_manager
            .get_token(token_id)
            .map(|token| token.get_value().to_owned())
            .map_err(|e| Error::exception(e.class_name(), e.message().as_bytes()))
    }
}

/// `csrf_token`: `getCsrfToken()` on the runtime.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn csrf_token(call: &Call<'_>, arguments: Vec<Value>) -> R {
    const METHOD: &str = "Symfony\\Bridge\\Twig\\Extension\\CsrfRuntime::getCsrfToken";
    let runtime = call.env.runtime_of::<CsrfRuntime>(CsrfRuntime::CLASS)?;
    let token_id = php::string(
        arguments.first().unwrap_or(&Value::Null),
        METHOD,
        1,
        "tokenId",
    )?;
    let value = runtime.get_csrf_token(&token_id.to_string_lossy())?;
    Ok(Value::String(PhpString::from(value)))
}
