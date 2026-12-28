//! Port of Symfony\Component\AssetMapper\ImportMap\BatchHttpClient.php:
//! a client that, before it sends a request, waits for the headers of
//! one pending response when 250 are pending, so that a resolver never
//! opens more connections than that.
//!
//! Only `request()` is ported: `JsDelivrEsmResolver` calls nothing else
//! (upstream's `DecoratorTrait` forwards `stream()` and `withOptions()`).
//!
//! Also the `RuntimeException` that `JsDelivrEsmResolver` and
//! `ImportMapVersionChecker` make of the first failed response.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/BatchHttpClient.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_client::contracts::{HttpClientInterface, Response, ResponseInterface};
use symfony_http_client_contracts::exception::ExceptionInterface;

use crate::exception::{Class, Error, Result};

const BATCH_SIZE: usize = 250;

/// `final class BatchHttpClient`.
pub(crate) struct BatchHttpClient {
    client: Arc<dyn HttpClientInterface>,
    /// `WeakMap $pendingRequests`.
    pending_requests: Mutex<Vec<Weak<dyn ResponseInterface>>>,
}

impl fmt::Debug for BatchHttpClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BatchHttpClient").finish_non_exhaustive()
    }
}

/// `$response->getInfo('http_code')` is truthy.
fn has_status(response: &dyn ResponseInterface) -> bool {
    !matches!(
        response.get_info(Some("http_code")),
        Value::Null | Value::Int(0) | Value::Bool(false)
    )
}

impl BatchHttpClient {
    pub(crate) fn new(client: Arc<dyn HttpClientInterface>) -> Self {
        Self {
            client,
            pending_requests: Mutex::new(Vec::new()),
        }
    }

    /// `request($method, $url, $options)`.
    pub(crate) fn request(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
    ) -> symfony_http_client::exception::Result<Response> {
        let mut pending = self
            .pending_requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut pending_requests: Vec<Response> = Vec::new();
        pending.retain(|weak| {
            let Some(response) = weak.upgrade() else {
                return false;
            };
            if has_status(response.as_ref()) {
                false
            } else {
                pending_requests.push(response);
                true
            }
        });

        if pending_requests.len() >= BATCH_SIZE {
            for item in self.client.stream(pending_requests, None) {
                let (response, chunk) = item?;
                if !chunk.is_timeout()? && chunk.is_first()? {
                    // ignore 3/4/5xx
                    response.get_status_code()?;
                    pending.retain(|weak| {
                        weak.upgrade()
                            .is_some_and(|other| !Arc::ptr_eq(&other, &response))
                    });
                    break;
                }
            }
        }

        let response = self.client.request(method, url, options)?;
        pending.push(Arc::downgrade(&response));

        Ok(response)
    }
}

/// An HTTP exception (`HttpExceptionInterface`): a 3xx, 4xx or 5xx.
pub(crate) fn is_http_exception(e: &symfony_http_client::Exception) -> bool {
    matches!(
        e.interface(),
        Some(
            ExceptionInterface::Client
                | ExceptionInterface::Redirection
                | ExceptionInterface::Server
        )
    )
}

/// `($errors[0][1] ?? null)?->getHeaders()`, and the `RuntimeException`
/// with the response's body for an HTTP exception; `message` gets the
/// status code and the names, joined by `", "`.
pub(crate) fn throw_first_error(
    errors: &[(Vec<u8>, Response)],
    message: impl Fn(i64, &str) -> String,
) -> Result<()> {
    let Some((_, first)) = errors.first() else {
        return Ok(());
    };
    match first.get_headers(true) {
        Ok(_) => Ok(()),
        Err(e) if is_http_exception(&e) => {
            let response = e.response().cloned().unwrap_or_else(|| Arc::clone(first));
            let packages: Vec<_> = errors
                .iter()
                .map(|(name, _)| String::from_utf8_lossy(name).into_owned())
                .collect();
            let head = message(response.get_status_code()?, &packages.join("\", \""));
            let body = response.get_content(false)?;
            Err(
                Error::new(Class::Runtime, [head.as_bytes(), body.as_bytes()].concat())
                    .with_previous(Some(e.into())),
            )
        }
        Err(e) => Err(e.into()),
    }
}
