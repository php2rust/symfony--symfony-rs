//! Port of Symfony\Component\HttpKernel\Fragment\FragmentUriGenerator.php
//! and FragmentUriGeneratorInterface.php: the URI of a controller under
//! the fragment path, its attributes (with the request's format and
//! locale) in a `_path` query parameter, signed or not.
//!
//! The reference is changed as PHP changes the object it is given: it
//! gets `_format`, `_locale` and `_controller` attributes and a `_path`
//! query parameter.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Fragment/FragmentUriGenerator.php Fragment/FragmentUriGeneratorInterface.php

use php_value::url::http_build_query;
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::uri_signer::UriSigner;

use crate::controller_reference::ControllerReference;
use crate::exception::{PhpClass, PhpException, Throwable};

/// `FragmentUriGeneratorInterface`.
pub trait FragmentUriGeneratorInterface: Send + Sync {
    /// `generate($controller, $request, $absolute, $strict, $sign)`.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's signature")]
    fn generate(
        &self,
        controller: &mut ControllerReference,
        request: Option<&RequestHandle>,
        absolute: bool,
        strict: bool,
        sign: bool,
    ) -> Result<PhpString, Throwable>;
}

/// `Symfony\Component\HttpKernel\Fragment\FragmentUriGenerator`.
#[derive(Debug, Clone)]
pub struct FragmentUriGenerator {
    fragment_path: PhpString,
    signer: Option<UriSigner>,
    request_stack: Option<RequestStack>,
}

fn logic(message: impl Into<PhpString>) -> Throwable {
    PhpException::new(PhpClass::LogicException, message).throwable()
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    std::sync::Arc::new(error)
}

/// `http_build_query($data, '', '&')`; an object value, which this port
/// does not encode, is refused.
fn build_query(data: &PhpArray) -> Result<Vec<u8>, Throwable> {
    http_build_query(data, b"&")
        .ok_or_else(|| logic("http_build_query() of an object is not ported."))
}

/// `isset($array[$key])`.
fn is_set(array: &PhpArray, key: &str) -> bool {
    array.get(&Key::from(key)).is_some_and(|v| !v.is_null())
}

/// `checkNonScalar($values)`: arrays are walked; a value that is neither
/// a scalar nor `null` is a `LogicException`.
fn check_non_scalar(values: &PhpArray) -> Result<(), Throwable> {
    for (key, value) in values.iter() {
        match value {
            Value::Array(values) => check_non_scalar(values)?,
            Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {}
            _ => {
                let key = match key {
                    Key::Int(i) => i.to_string(),
                    Key::Str(s) => s.to_string_lossy().into_owned(),
                };
                return Err(logic(format!(
                    "Controller attributes cannot contain non-scalar/non-null values (value for key \"{key}\" is not a scalar or null)."
                )));
            }
        }
    }
    Ok(())
}

impl FragmentUriGenerator {
    /// `new FragmentUriGenerator($fragmentPath, $signer, $requestStack)`.
    pub fn new(
        fragment_path: impl Into<PhpString>,
        signer: Option<UriSigner>,
        request_stack: Option<RequestStack>,
    ) -> Self {
        Self {
            fragment_path: fragment_path.into(),
            signer,
            request_stack,
        }
    }
}

impl FragmentUriGeneratorInterface for FragmentUriGenerator {
    fn generate(
        &self,
        controller: &mut ControllerReference,
        request: Option<&RequestHandle>,
        absolute: bool,
        strict: bool,
        sign: bool,
    ) -> Result<PhpString, Throwable> {
        let request = match request {
            Some(request) => request.clone(),
            None => self
                .request_stack
                .as_ref()
                .and_then(RequestStack::get_current_request)
                .ok_or_else(|| {
                    logic("Generating a fragment URL can only be done when handling a Request.")
                })?,
        };

        if sign && self.signer.is_none() {
            return Err(logic(
                "You must use a URI when using the ESI rendering strategy or set a URL signer.",
            ));
        }

        if strict {
            check_non_scalar(&controller.attributes)?;
        }

        request.with_mut(|request| -> Result<PhpString, Throwable> {
            // We need to forward the current _format and _locale values as we don't have
            // a proper routing pattern to do the job for us.
            // This makes things inconsistent if you switch from rendering a controller
            // to rendering a route if the route pattern does not contain the special
            // _format and _locale placeholders.
            if !is_set(&controller.attributes, "_format") {
                let format = request
                    .get_request_format(Some("html"))
                    .map_err(foundation)?
                    .map_or(Value::Null, Value::String);
                controller.attributes.insert("_format", format);
            }
            if !is_set(&controller.attributes, "_locale") {
                controller
                    .attributes
                    .insert("_locale", Value::String(request.get_locale()));
            }

            controller
                .attributes
                .insert("_controller", Value::String(controller.controller.clone()));

            let path_query = build_query(&controller.attributes)?;
            controller
                .query
                .insert("_path", Value::String(PhpString::from(path_query)));
            let path = [
                self.fragment_path.as_bytes(),
                b"?",
                &build_query(&controller.query)?,
            ]
            .concat();

            // we need to sign the absolute URI, but want to return the path only.
            let fragment_uri = if sign || absolute {
                request.get_uri_for_path(&path).map_err(foundation)?
            } else {
                let base_url = request.get_base_url().map_err(foundation)?;
                PhpString::from([base_url.as_bytes(), &path].concat())
            };

            let Some(signer) = self.signer.as_ref().filter(|_| sign) else {
                return Ok(fragment_uri);
            };

            let fragment_uri = signer
                .sign(fragment_uri.as_bytes(), None)
                .map_err(foundation)?;

            if absolute {
                return Ok(fragment_uri);
            }
            let host = request.get_scheme_and_http_host().map_err(foundation)?;
            Ok(PhpString::from(
                fragment_uri
                    .as_bytes()
                    .get(host.as_bytes().len()..)
                    .unwrap_or_default(),
            ))
        })
    }
}
