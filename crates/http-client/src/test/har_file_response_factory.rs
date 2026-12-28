//! Port of Symfony\Component\HttpClient\Test\HarFileResponseFactory.php: a
//! `MockHttpClient` factory that answers from the entries of an HTTP
//! Archive (HAR) file.
//!
//! Upstream: symfony/http-client Test/HarFileResponseFactory.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::contracts::Response;
use crate::exception::Result;
use crate::har::HarFile;
use crate::mock_http_client::{ResponseFactory, Returned};

/// `HarFileResponseFactory`.
#[derive(Debug)]
pub struct HarFileResponseFactory {
    state: Mutex<State>,
}

/// `$archiveFile` and `$consumed`.
#[derive(Debug)]
struct State {
    archive_file: Vec<u8>,
    consumed: Vec<usize>,
}

impl HarFileResponseFactory {
    /// `new HarFileResponseFactory($archiveFile)`.
    pub fn new(archive_file: impl Into<Vec<u8>>) -> Self {
        Self {
            state: Mutex::new(State {
                archive_file: archive_file.into(),
                consumed: Vec::new(),
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `setArchiveFile($archiveFile)`.
    pub fn set_archive_file(&self, archive_file: impl Into<Vec<u8>>) {
        *self.state() = State {
            archive_file: archive_file.into(),
            consumed: Vec::new(),
        };
    }

    /// `__invoke($method, $url, $options)`: the response of the first
    /// entry with this method, URL and (when the request has a string one)
    /// body that was not served yet, or else of the last one.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when the file does not exist, a
    /// `\JsonException` when it is not JSON, a
    /// `HarEntryNotFoundException` when no entry matches.
    pub fn invoke(&self, method: &str, url: &[u8], options: &PhpArray) -> Result<Response> {
        let mut state = self.state();
        let har = HarFile::from_file(&state.archive_file)?;
        let body = match options.get(&Key::from("body")) {
            Some(Value::String(body)) => Some(body.as_bytes()),
            _ => None,
        };
        let index = har.find_entry_index(method, url, body, &state.consumed, true)?;
        state.consumed.push(index);

        har.create_response(index)
    }
}

/// The factory as `MockHttpClient`'s callable.
impl From<Arc<HarFileResponseFactory>> for ResponseFactory {
    fn from(factory: Arc<HarFileResponseFactory>) -> Self {
        Self::callback(move |method, url, options| {
            factory.invoke(method, url, options).map(Returned::Response)
        })
    }
}
