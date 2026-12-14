//! Port of Symfony\Component\Console\Debug\CliRequest.php: the request a
//! profiled command runs as, whose URI is the command line, whose method
//! is `INTERACTIVE` or `BATCH`, whose client IP is the application's name
//! and version, and whose response's status code is the exit code.
//!
//! The request is an http-foundation [`Request`] (in a [`RequestHandle`],
//! as a request stack holds it) with the attributes `_controller` (the
//! traced command's class) and `_virtual_type` (`command`). The methods
//! the PHP subclass overrides are read through [`of`] by the profiler
//! (`Profiler::collect()`), which asks the request for its URI, method
//! and client IP. A `CliRequest` is known by [`of`] from [`CliRequest::new`]
//! until [`CliRequest::forget`] (when the request stack pops it).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Debug/CliRequest.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Handle, Key, PhpArray, Value, php_array};
use symfony_console::command::traceable_command::TraceableCommand;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

/// The `CliRequest`s made and not forgotten.
static REQUESTS: Mutex<Vec<Arc<CliRequest>>> = Mutex::new(Vec::new());

/// `CliRequest`.
#[derive(Debug)]
pub struct CliRequest {
    /// `$command`.
    pub command: TraceableCommand,
    request: RequestHandle,
}

impl CliRequest {
    /// `new CliRequest($command)`, with `$server` as `$_SERVER`.
    ///
    /// # Errors
    ///
    /// What making the request gives.
    pub fn new(
        command: TraceableCommand,
        server: PhpArray,
    ) -> symfony_http_foundation::exception::Result<Arc<Self>> {
        let class = command.command().lock().class().to_owned();
        let request = Request::new(Parameters {
            attributes: php_array!["_controller" => class, "_virtual_type" => "command"],
            server,
            ..Parameters::default()
        })?;
        let cli = Arc::new(Self {
            command,
            request: Handle::new(request),
        });
        REQUESTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&cli));
        Ok(cli)
    }

    /// The request, as a request stack holds it.
    pub fn request(&self) -> &RequestHandle {
        &self.request
    }

    /// Forgets the request: [`of`] no longer finds it.
    pub fn forget(&self) {
        REQUESTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|cli| !cli.request.same(&self.request));
    }

    /// `getUri()`: the console binary and the command's input.
    pub fn get_uri(&self) -> String {
        let server = self.request.with(|r| r.server().all().clone());
        let binary = match server.get(&Key::from("SYMFONY_CLI_BINARY_NAME")) {
            Some(name) => format!("{} console", text(name)),
            None => server
                .get(&Key::from("argv"))
                .and_then(Value::as_array)
                .and_then(|argv| argv.get(&Key::Int(0)))
                .map_or_else(String::new, text),
        };
        let input = self.command.trace().input.clone().unwrap_or_default();

        format!("{binary} {input}")
    }

    /// `getMethod()`.
    pub fn get_method(&self) -> &'static str {
        if self.command.trace().is_interactive {
            "INTERACTIVE"
        } else {
            "BATCH"
        }
    }

    /// `getResponse()`: a response whose status code is the exit code.
    ///
    /// # Errors
    ///
    /// What making the response gives.
    pub fn get_response(&self) -> symfony_http_foundation::exception::Result<Response> {
        let mut response = Response::new(None::<&str>, 200, ResponseHeaderBag::empty())?;
        // getStatusCode() is final and setStatusCode() rejects an exit code
        let exit_code = self.command.trace().exit_code.unwrap_or_default();
        let _ = response.set_status_code(exit_code, None);
        Ok(response)
    }

    /// `getClientIp()`: the application's name and version.
    pub fn get_client_ip(&self) -> String {
        let application = self.command.command().lock().get_application().cloned();
        application.map_or_else(
            || " ".to_owned(),
            |handle| {
                let application = handle.application();
                format!("{} {}", application.get_name(), application.get_version())
            },
        )
    }
}

/// The value as PHP's string concatenation shows it.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

/// The `CliRequest` whose request `request` is, if it is one.
pub fn of(request: &RequestHandle) -> Option<Arc<CliRequest>> {
    REQUESTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|cli| cli.request.same(request))
        .cloned()
}
