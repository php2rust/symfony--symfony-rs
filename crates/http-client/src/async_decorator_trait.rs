//! Port of Symfony\Component\HttpClient\AsyncDecoratorTrait.php: the
//! `stream()` of a decorator whose `request()` gives `AsyncResponse`s.
//!
//! A decorator calls [`stream`] from its `HttpClientInterface::stream()`
//! with its class name. PHP wraps the generator in a `ResponseStream`;
//! here the generator is the [`ResponseStream`] itself.
//!
//! Upstream: symfony/http-client AsyncDecoratorTrait.php Response/ResponseStream.php

use std::sync::Arc;

use crate::contracts::{Response, ResponseStream};
use crate::exception::Exception;
use crate::response::async_response::AsyncResponse;

/// `stream($responses, $timeout)` of a decorator of class `class`.
pub fn stream(responses: Vec<Response>, timeout: Option<f64>, class: &str) -> ResponseStream {
    let mut async_responses = Vec::with_capacity(responses.len());
    for response in responses {
        // A response's `Debug` is its class name.
        let given = format!("{response:?}");
        let Ok(response) = response.into_any().downcast::<AsyncResponse>() else {
            let error = Exception::other(
                "TypeError",
                format!(
                    "\"{class}::stream()\" expects parameter 1 to be an iterable of AsyncResponse objects, \"{given}\" given."
                ),
            );
            return Box::new(std::iter::once(Err(error)));
        };
        async_responses.push(response);
    }

    Box::new(AsyncResponse::stream(
        async_responses,
        timeout,
        Some(class.to_owned()),
    ))
}

/// The response as an `AsyncResponse`, when it is one.
pub fn as_async(response: &Response) -> Option<Arc<AsyncResponse>> {
    Arc::clone(response)
        .into_any()
        .downcast::<AsyncResponse>()
        .ok()
}
