//! Port of Tests/Fixtures/ShutdownAwareClient.php and ResettableClient.php,
//! and of the test that the decorators share:
//! `testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly()`.
//!
//! PHP calls `reset(true)` for a shutdown; here it is `shutdown()`, and a
//! client that does not implement `ShutdownInterface` gets `reset()`.
//!
//! Upstream: symfony/http-client Tests/Fixtures/ShutdownAwareClient.php Tests/Fixtures/ResettableClient.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_http_client::{
    Exception, HttpClientInterface, MockHttpClient, Response, ResponseFactory, ResponseStream,
};

/// `$resets`: the `$shutdown` flag of each call.
type Resets = Arc<Mutex<Vec<bool>>>;

/// The mock clients: `ShutdownAwareClient`, or `ResettableClient` when it
/// does not know the flag.
pub struct RecordingClient {
    client: MockHttpClient,
    shutdown_aware: bool,
    resets: Resets,
}

impl RecordingClient {
    fn new(shutdown_aware: bool) -> (Self, Resets) {
        let resets = Resets::default();
        let client = Self {
            client: MockHttpClient::with_factory(ResponseFactory::None),
            shutdown_aware,
            resets: Arc::clone(&resets),
        };
        (client, resets)
    }

    fn record(&self, shutdown: bool) {
        self.resets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(shutdown);
        self.client.reset();
    }
}

impl HttpClientInterface for RecordingClient {
    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response, Exception> {
        self.client.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.client.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self, Exception> {
        Ok(Self {
            client: self.client.with_options(options)?,
            shutdown_aware: self.shutdown_aware,
            resets: Arc::clone(&self.resets),
        })
    }

    fn reset(&self) {
        self.record(false);
    }

    fn shutdown(&self) {
        self.record(self.shutdown_aware);
    }
}

/// The body of the test: `decorate` makes the decorator of the inner
/// client, as a function that calls `reset($shutdown)` on it.
pub fn forwards_the_shutdown_flag<F: Fn(bool)>(decorate: impl Fn(RecordingClient) -> F) {
    let (inner, resets) = RecordingClient::new(true);
    let reset = decorate(inner);
    reset(false);
    reset(true);
    assert_eq!(vec![false, true], *resets.lock().unwrap());

    let (inner, resets) = RecordingClient::new(false);
    decorate(inner)(true);
    assert_eq!(vec![false], *resets.lock().unwrap());
}

/// [`forwards_the_shutdown_flag`] for a decorator that is a client.
pub fn client_forwards_the_shutdown_flag<C: HttpClientInterface>(
    decorate: impl Fn(RecordingClient) -> C,
) {
    forwards_the_shutdown_flag(|inner| {
        let client = decorate(inner);
        move |shutdown| {
            if shutdown {
                client.shutdown();
            } else {
                client.reset();
            }
        }
    });
}
