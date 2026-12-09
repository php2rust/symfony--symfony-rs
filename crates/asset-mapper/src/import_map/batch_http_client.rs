//! Port of Symfony\Component\AssetMapper\ImportMap\BatchHttpClient.php:
//! a client that, before it sends a request, waits for the headers of
//! one pending response when 250 are pending, so that a resolver never
//! opens more connections than that.
//!
//! Only `request()` is ported: `JsDelivrEsmResolver` calls nothing else
//! (upstream's `DecoratorTrait` forwards `stream()` and `withOptions()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper ImportMap/BatchHttpClient.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use php_value::{PhpArray, Value};
use symfony_http_client::contracts::{HttpClientInterface, Response, ResponseInterface};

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
