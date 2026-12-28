//! Port of Symfony\Component\HttpKernel\Profiler\Profiler.php: collects a
//! request's profile with its data collectors and keeps it in a storage.
//!
//! Upstream: symfony/http-kernel Profiler/Profiler.php

use std::fmt::Write as _;
use std::sync::{Arc, PoisonError};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpString, Value, clock, numeric};
use psr_log::{LoggerInterface, context};
use symfony_http_foundation::exception::Class as FoundationClass;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;

use super::collector::{Collector, collector};
use super::profile::{Profile, ProfileRef};
use super::profiler_storage_interface::{Find, ProfilerStorageInterface};
use crate::controller::ResponseHandle;
use crate::exception::{PhpClass, PhpException, Throwable};

/// `Profiler` (a `ResetInterface`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $enabled and $initiallyEnabled"
)]
pub struct Profiler {
    storage: Arc<dyn ProfilerStorageInterface>,
    logger: Option<Arc<dyn LoggerInterface>>,
    collectors: Vec<(String, Collector)>,
    enabled: bool,
    initially_enabled: bool,
}

impl std::fmt::Debug for Profiler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Profiler")
            .field("storage", &self.storage.class())
            .field(
                "collectors",
                &self.collectors.iter().map(|(n, _)| n).collect::<Vec<_>>(),
            )
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

/// `bin2hex(random_bytes(3))`, a profile token.
///
/// # Errors
///
/// A `RuntimeException` when the system has no random bytes.
pub fn token() -> Result<String, Throwable> {
    let mut bytes = [0u8; 3];
    getrandom::fill(&mut bytes)
        .map_err(|e| PhpException::new(PhpClass::RuntimeException, e.to_string()).throwable())?;
    Ok(bytes.iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    }))
}

impl Profiler {
    /// `new Profiler($storage, $logger, $enabled)`.
    pub fn new(
        storage: Arc<dyn ProfilerStorageInterface>,
        logger: Option<Arc<dyn LoggerInterface>>,
        enabled: bool,
    ) -> Self {
        Self {
            storage,
            logger,
            collectors: Vec::new(),
            enabled,
            initially_enabled: enabled,
        }
    }

    /// `disable()`.
    pub const fn disable(&mut self) {
        self.enabled = false;
    }

    /// `enable()`.
    pub const fn enable(&mut self) {
        self.enabled = true;
    }

    /// `isEnabled()`.
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// `loadProfileFromResponse($response)`: the profile of its
    /// `X-Debug-Token`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    pub fn load_profile_from_response(
        &self,
        response: &Response,
    ) -> Result<Option<ProfileRef>, Throwable> {
        let token = response.headers().get("X-Debug-Token", None);
        match token {
            Some(token) if !token.as_bytes().is_empty() && token.as_bytes() != b"0" => {
                self.load_profile(&String::from_utf8_lossy(token.as_bytes()))
            }
            _ => Ok(None),
        }
    }

    /// `loadProfile($token)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    pub fn load_profile(&self, token: &str) -> Result<Option<ProfileRef>, Throwable> {
        self.storage.read(token)
    }

    /// `saveProfile($profile)`: the late collectors collect, a logger
    /// collector with errors marks the profile, and the storage writes it.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    pub fn save_profile(&self, profile: &ProfileRef) -> Result<bool, Throwable> {
        // late collect
        for (_, collector) in profile.get_collectors() {
            collector
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .late_collect();
        }

        // Update hasErrors flag to include error-level logs (available after lateCollect)
        if !profile.has_errors()
            && profile.has_collector("logger")
            && let Ok(logger) = profile.get_collector("logger")
            && logger
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .count_errors()
                .is_some_and(|errors| errors > 0)
        {
            profile.set_has_errors(true);
        }

        if !profile.has_dump()
            && let Ok(dump) = profile.get_collector("dump")
            && dump
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .dumps_count()
                .is_some_and(|dumps| dumps > 0)
        {
            profile.set_has_dump(true);
        }

        let ret = self.storage.write(profile)?;
        if !ret && let Some(logger) = &self.logger {
            logger.warning(
                "Unable to store the profiler information.",
                context([("configured_storage", self.storage.class())]),
            );
        }
        Ok(ret)
    }

    /// `purge()`.
    pub fn purge(&self) {
        self.storage.purge();
    }

    /// `find($ip, $url, $limit, $method, $start, $end, $statusCode,
    /// $filter)`: `start` and `end` are dates in PHP's formats (or
    /// timestamps); those of `criteria` are replaced.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    pub fn find(
        &self,
        criteria: &Find<'_>,
        start: Option<&str>,
        end: Option<&str>,
    ) -> Result<Vec<php2rs_compatibility_tools::value::PhpArray>, Throwable> {
        let criteria = criteria.between(Self::get_timestamp(start), Self::get_timestamp(end));
        self.storage.find(&criteria)
    }

    /// `collect($request, $response, $exception)`: a new profile, `None`
    /// when disabled. The response gets its `X-Debug-Token`.
    ///
    /// # Errors
    ///
    /// What reading the request throws (other than conflicting headers),
    /// or what a collector throws.
    pub fn collect(
        &self,
        request: &RequestHandle,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        let Some(profile) = self.start_profile(request, response, exception)? else {
            return Ok(None);
        };
        self.fill_profile(profile, request, response, exception)
            .map(Some)
    }

    /// `collect($request, $response, $exception)` of a response that others
    /// hold too: a collector can read it by its own handle (the security
    /// collector reads the response that a firewall listener set).
    ///
    /// # Errors
    ///
    /// Those of [`Self::collect`].
    pub fn collect_shared(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
        exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        let profile =
            response.with_mut(|response| self.start_profile(request, response, exception))?;
        let Some(profile) = profile else {
            return Ok(None);
        };
        // The response is not locked while the collectors work.
        let mut copy = response.get();
        let filled = self.fill_profile(profile, request, &mut copy, exception);
        response.replace(copy);
        filled.map(Some)
    }

    /// The new profile with what `collect()` reads itself, `None` when
    /// disabled. The response gets its `X-Debug-Token`.
    fn start_profile(
        &self,
        request: &RequestHandle,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        if !self.enabled {
            return Ok(None);
        }

        let profile = Profile::new(token()?);
        profile.set_time(clock::time());
        profile.set_status_code(response.get_status_code());
        if let Some(cli) = crate::console::cli_request::of(request) {
            // A `CliRequest` overrides getUri(), getMethod() and getClientIp().
            profile.set_url(Some(PhpString::from(cli.get_uri())));
            profile.set_method(PhpString::from(cli.get_method()));
            profile.set_ip(Some(PhpString::from(cli.get_client_ip())));
        } else {
            profile.set_url(Some(
                request.with_mut(Request::get_uri).map_err(foundation)?,
            ));
            profile.set_method(request.with_mut(Request::get_method).map_err(foundation)?);
            match request.with_mut(Request::get_client_ip) {
                Ok(ip) => profile.set_ip(ip),
                Err(e) if FoundationClass::ConflictingHeaders == e.class() => {
                    profile.set_ip(Some(PhpString::from("Unknown")));
                }
                Err(e) => return Err(foundation(e)),
            }
        }

        let virtual_type = request.with(|r| {
            r.attributes()
                .has("_virtual_type")
                .then(|| r.attributes().get("_virtual_type", Value::Null))
        });
        if let Some(virtual_type) = virtual_type {
            profile.set_virtual_type(virtual_type.to_php_string());
        }

        profile.set_has_errors(exception.is_some());

        if let Some(prev_token) = response.headers().get("X-Debug-Token", None)
            && !prev_token.as_bytes().is_empty()
            && prev_token.as_bytes() != b"0"
        {
            response
                .headers_mut()
                .set(b"X-Previous-Debug-Token", prev_token, true)
                .map_err(foundation)?;
        }

        response
            .headers_mut()
            .set(b"X-Debug-Token", PhpString::from(profile.get_token()), true)
            .map_err(foundation)?;
        Ok(Some(profile))
    }

    /// Runs the collectors, and adds a copy of each to the profile.
    fn fill_profile(
        &self,
        profile: ProfileRef,
        request: &RequestHandle,
        response: &mut Response,
        exception: Option<&Throwable>,
    ) -> Result<ProfileRef, Throwable> {
        for (_, shared) in &self.collectors {
            let mut collector_ref = shared.lock().unwrap_or_else(PoisonError::into_inner);
            collector_ref.try_collect_handle(request, response, exception)?;

            // we need to clone for sub-requests
            profile.add_collector(collector(collector_ref.clone_collector()));
        }

        Ok(profile)
    }

    /// `reset()`: the collectors are reset and the profiler is enabled as
    /// it was made.
    pub fn reset(&mut self) {
        for (_, collector) in &self.collectors {
            collector
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .reset();
        }
        self.enabled = self.initially_enabled;
    }

    /// `all()`.
    pub fn all(&self) -> Vec<(String, Collector)> {
        self.collectors.clone()
    }

    /// `set($collectors)`.
    pub fn set(&mut self, collectors: Vec<Collector>) {
        self.collectors.clear();
        for collector in collectors {
            self.add(collector);
        }
    }

    /// `add($collector)`, by its `getName()`.
    pub fn add(&mut self, collector: Collector) {
        let name = collector
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_name();
        // A PHP array: a known name keeps its place.
        if let Some(slot) = self.collectors.iter_mut().find(|(n, _)| *n == name) {
            slot.1 = collector;
        } else {
            self.collectors.push((name, collector));
        }
    }

    /// `has($name)`.
    pub fn has(&self, name: &str) -> bool {
        self.collectors.iter().any(|(n, _)| n == name)
    }

    /// `get($name)`.
    ///
    /// # Errors
    ///
    /// The `\InvalidArgumentException` for a name without a collector.
    pub fn get(&self, name: &str) -> Result<Collector, Throwable> {
        self.collectors
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| Arc::clone(c))
            .ok_or_else(|| {
                PhpException::new(
                    PhpClass::InvalidArgumentException,
                    format!("Collector \"{name}\" does not exist."),
                )
                .throwable()
            })
    }

    /// `getTimestamp($value)`: `null` for `null`, `''` or a date PHP
    /// cannot read; a numeric string is a timestamp.
    fn get_timestamp(value: Option<&str>) -> Option<i64> {
        let value = value.filter(|v| !v.is_empty())?;
        let value = if numeric::is_numeric(value.as_bytes()) {
            format!("@{value}")
        } else {
            value.to_owned()
        };
        DateTimeImmutable::new(&value, None)
            .ok()
            .map(|date| date.get_timestamp())
    }
}
