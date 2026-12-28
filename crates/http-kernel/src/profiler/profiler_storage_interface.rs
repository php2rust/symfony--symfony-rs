//! Port of Symfony\Component\HttpKernel\Profiler\ProfilerStorageInterface.php.
//!
//! `find()` takes its criteria as one [`Find`] value.
//!
//! Upstream: symfony/http-kernel Profiler/ProfilerStorageInterface.php

use php2rs_compatibility_tools::value::PhpArray;

use super::profile::ProfileRef;
use crate::exception::Throwable;

/// `find()`'s `$filter`: `false` drops a profile row.
pub type Filter<'a> = &'a dyn Fn(&PhpArray) -> bool;

/// The criteria of `find()`, each `null` (`None`) by default.
#[derive(Default, Clone, Copy)]
pub struct Find<'a> {
    pub ip: Option<&'a [u8]>,
    pub url: Option<&'a [u8]>,
    /// The most rows to return; with `None`, none.
    pub limit: Option<i64>,
    pub method: Option<&'a [u8]>,
    /// The earliest time, a Unix timestamp.
    pub start: Option<i64>,
    /// The latest time, a Unix timestamp.
    pub end: Option<i64>,
    pub status_code: Option<&'a [u8]>,
    pub filter: Option<Filter<'a>>,
}

impl std::fmt::Debug for Find<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Find")
            .field("ip", &self.ip)
            .field("url", &self.url)
            .field("limit", &self.limit)
            .field("method", &self.method)
            .field("start", &self.start)
            .field("end", &self.end)
            .field("status_code", &self.status_code)
            .field("filter", &self.filter.is_some())
            .finish()
    }
}

impl<'a> Find<'a> {
    /// `find($ip, $url, $limit, $method)`.
    pub fn new(
        ip: Option<&'a str>,
        url: Option<&'a str>,
        limit: Option<i64>,
        method: Option<&'a str>,
    ) -> Self {
        Self {
            ip: ip.map(str::as_bytes),
            url: url.map(str::as_bytes),
            limit,
            method: method.map(str::as_bytes),
            ..Self::default()
        }
    }

    /// With `$start` and `$end`.
    #[must_use]
    pub const fn between(mut self, start: Option<i64>, end: Option<i64>) -> Self {
        self.start = start;
        self.end = end;
        self
    }

    /// With `$statusCode`.
    #[must_use]
    pub const fn status_code(mut self, status_code: Option<&'a str>) -> Self {
        self.status_code = match status_code {
            Some(code) => Some(code.as_bytes()),
            None => None,
        };
        self
    }

    /// With `$filter`.
    #[must_use]
    pub fn filter(mut self, filter: Filter<'a>) -> Self {
        self.filter = Some(filter);
        self
    }
}

/// `ProfilerStorageInterface` (internal upstream; `FileProfilerStorage` is
/// the only implementation).
pub trait ProfilerStorageInterface: Send + Sync {
    /// The storage's class, for the profiler's log context.
    fn class(&self) -> &str;

    /// `find(...)`: the matching index rows, newest first.
    ///
    /// # Errors
    ///
    /// The storage could not be read.
    fn find(&self, criteria: &Find<'_>) -> Result<Vec<PhpArray>, Throwable>;

    /// `read($token)`: `None` when the token has no profile.
    ///
    /// # Errors
    ///
    /// What the profile's data throws when it is restored.
    fn read(&self, token: &str) -> Result<Option<ProfileRef>, Throwable>;

    /// `write($profile)`: `false` when the profile could not be stored.
    ///
    /// # Errors
    ///
    /// An invalid token, or a directory that cannot be created.
    fn write(&self, profile: &ProfileRef) -> Result<bool, Throwable>;

    /// `purge()`.
    fn purge(&self);
}
