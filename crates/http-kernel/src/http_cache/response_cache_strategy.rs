//! Port of Symfony\Component\HttpKernel\HttpCache\ResponseCacheStrategy.php:
//! the main response gets the smallest TTL of its embedded responses, or
//! is validated when one of them must be.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpCache/ResponseCacheStrategy.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;
use php2rs_compatibility_tools::value::numeric::int_cast;
use php2rs_compatibility_tools::value::{Key, PhpString, Value};
use symfony_http_foundation::header_bag::HeaderValues;
use symfony_http_foundation::response::Response;

use super::response_cache_strategy_interface::ResponseCacheStrategyInterface;
use crate::exception::Throwable;

/// Cache-Control headers that are sent to the final response if they appear in ANY of the responses.
const OVERRIDE_DIRECTIVES: [&str; 6] = [
    "private",
    "no-cache",
    "no-store",
    "no-transform",
    "must-revalidate",
    "proxy-revalidate",
];

/// Cache-Control headers that are sent to the final response if they appear in ALL of the responses.
const INHERIT_DIRECTIVES: [&str; 2] = ["public", "immutable"];

/// The keys of `$flagDirectives`, in their order.
const FLAG_DIRECTIVES: [&str; 8] = [
    "no-cache",
    "no-store",
    "no-transform",
    "must-revalidate",
    "proxy-revalidate",
    "public",
    "private",
    "immutable",
];

/// A `$ageDirectives` value: `null`, `false` or a number of seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Age {
    Null,
    False,
    Seconds(i64),
}

/// `$this->lastModified`: `null`, `false` or a date.
#[derive(Debug, Clone)]
enum LastModified {
    Null,
    False,
    Date(DateTimeImmutable),
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

/// `ResponseCacheStrategy`.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
pub struct ResponseCacheStrategy {
    embedded_responses: i64,
    is_not_cacheable_response_embedded: bool,
    age: i64,
    last_modified: LastModified,
    /// `$this->vary`: the header names, by their lowercase names.
    vary: Vec<(Vec<u8>, PhpString)>,
    /// `$this->flagDirectives`, in `FLAG_DIRECTIVES` order (`None` is
    /// null).
    flag_directives: [Option<bool>; 8],
    max_age: Age,
    s_maxage: Age,
    expires: bool,
}

impl Default for ResponseCacheStrategy {
    fn default() -> Self {
        Self::new()
    }
}

/// `max()` of two dates, the first one when they are equal.
fn later(a: DateTimeImmutable, b: DateTimeImmutable) -> DateTimeImmutable {
    if (b.timestamp(), b.microsecond()) > (a.timestamp(), a.microsecond()) {
        b
    } else {
        a
    }
}

impl ResponseCacheStrategy {
    /// `new ResponseCacheStrategy()`.
    pub fn new() -> Self {
        Self {
            embedded_responses: 0,
            is_not_cacheable_response_embedded: false,
            age: 0,
            last_modified: LastModified::Null,
            vary: Vec::new(),
            flag_directives: [None; 8],
            max_age: Age::Null,
            s_maxage: Age::Null,
            expires: false,
        }
    }

    fn flag(&mut self, directive: &str) -> &mut Option<bool> {
        let at = FLAG_DIRECTIVES
            .iter()
            .position(|d| *d == directive)
            .unwrap_or_default();
        &mut self.flag_directives[at]
    }

    fn age_directive(&mut self, directive: &str) -> &mut Age {
        if directive == "max-age" {
            &mut self.max_age
        } else {
            &mut self.s_maxage
        }
    }

    /// `restrictTargetedFields($response)`: fields like
    /// `CDN-Cache-Control` replace `Cache-Control` for the caches they
    /// target (RFC 9213). They are overwritten instead of removed, so that
    /// a 304 also updates the copy a CDN may have stored before.
    fn restrict_targeted_fields(response: &mut Response) -> Result<(), Throwable> {
        let cache_control = response.headers().get("Cache-Control", None);
        let names: Vec<Vec<u8>> = response
            .headers()
            .all_preserve_case()
            .iter()
            .map(|(name, _)| match name {
                Key::Int(i) => i.to_string().into_bytes(),
                Key::Str(name) => name.as_bytes().to_vec(),
            })
            .filter(|name| name.to_ascii_lowercase().ends_with(b"-cache-control"))
            .collect();
        for name in names {
            response
                .headers_mut()
                .set(&name, HeaderValues::One(cache_control.clone()), true)
                .map_err(foundation)?;
        }
        Ok(())
    }

    /// `willMakeFinalResponseUncacheable($response)`: RFC2616, Section 13.4.
    fn will_make_final_response_uncacheable(response: &Response) -> bool {
        // RFC2616: A response received with a status code of 200, 203, 300, 301 or 410 (RFC 9110 adds 308)
        // MAY be stored by a cache […] unless a cache-control directive prohibits caching.
        if response.headers().has_cache_control_directive("no-cache")
            || response.headers().has_cache_control_directive("no-store")
        {
            return true;
        }

        // Etag headers cannot be merged, they render the response uncacheable
        // by default (except if the response also has max-age etc.).
        if response.get_etag().is_none()
            && [200, 203, 300, 301, 308, 410].contains(&response.get_status_code())
        {
            return false;
        }

        // RFC2616: A response received with any other status code (e.g. status codes 302 and 307)
        // MUST NOT be returned in a reply to a subsequent request unless there are
        // cache-control directives or another header(s) that explicitly allow it.
        let cache_control = [
            "max-age",
            "s-maxage",
            "must-revalidate",
            "proxy-revalidate",
            "public",
            "private",
        ];
        if cache_control
            .iter()
            .any(|key| response.headers().has_cache_control_directive(key))
        {
            return false;
        }

        !response.headers().has("Expires")
    }

    /// `storeRelativeAgeDirective($directive, $value, $expires, $age)`:
    /// stores the lowest max-age/s-maxage/expires for the final response.
    fn store_relative_age_directive(
        &mut self,
        directive: &str,
        value: Option<i64>,
        expires: Option<i64>,
        age: i64,
    ) {
        if value.is_none() && expires.is_none() {
            *self.age_directive(directive) = Age::False;
        }

        let stored = *self.age_directive(directive);
        if stored != Age::False {
            let value = value
                .unwrap_or(i64::MAX)
                .min(expires.unwrap_or(i64::MAX))
                .wrapping_sub(age);
            *self.age_directive(directive) = match stored {
                Age::Seconds(current) => Age::Seconds(current.min(value)),
                _ => Age::Seconds(value),
            };
        }
    }
}

impl ResponseCacheStrategyInterface for ResponseCacheStrategy {
    fn add(&mut self, response: &Response) -> Result<(), Throwable> {
        self.embedded_responses += 1;

        for name in response.get_vary() {
            let key = name.as_bytes().to_ascii_lowercase();
            if !key.is_empty() && !self.vary.iter().any(|(known, _)| *known == key) {
                self.vary.push((key, name));
            }
        }

        for directive in OVERRIDE_DIRECTIVES {
            if response.headers().has_cache_control_directive(directive) {
                *self.flag(directive) = Some(true);
            }
        }

        for directive in INHERIT_DIRECTIVES {
            if *self.flag(directive) != Some(false) {
                *self.flag(directive) =
                    Some(response.headers().has_cache_control_directive(directive));
            }
        }

        let age = response.get_age().map_err(foundation)?;
        self.age = self.age.max(age);

        if Self::will_make_final_response_uncacheable(response) {
            self.is_not_cacheable_response_embedded = true;
            return Ok(());
        }

        let headers = response.headers();
        let max_age = headers
            .has_cache_control_directive("max-age")
            .then(|| int_cast(&headers.get_cache_control_directive("max-age")));
        let shared_max_age = if headers.has_cache_control_directive("s-maxage") {
            Some(int_cast(&headers.get_cache_control_directive("s-maxage")))
        } else {
            max_age
        };
        let expires = match response.get_expires().map_err(foundation)? {
            Some(expires) => {
                let date = response.get_date().map_err(foundation)?;
                Some(expires.timestamp() - date.map_or(0, |d| d.timestamp()))
            }
            None => None,
        };

        // See https://datatracker.ietf.org/doc/html/rfc7234#section-4.2.2
        // If a response is "public" but does not have maximum lifetime, heuristics might be applied.
        // Do not store NULL values so the final response can have more limiting value from other responses.
        let is_heuristically_cacheable = headers.has_cache_control_directive("public")
            && max_age.is_none()
            && shared_max_age.is_none()
            && expires.is_none();

        if !is_heuristically_cacheable || max_age.is_some() || expires.is_some() {
            self.store_relative_age_directive("max-age", max_age, expires, age);
        }

        if !is_heuristically_cacheable || shared_max_age.is_some() || expires.is_some() {
            self.store_relative_age_directive("s-maxage", shared_max_age, expires, age);
        }

        if expires.is_some() {
            self.expires = true;
        }

        if !matches!(self.last_modified, LastModified::False) {
            self.last_modified = match response.get_last_modified().map_err(foundation)? {
                Some(last_modified) => LastModified::Date(match &self.last_modified {
                    LastModified::Date(current) => later(current.clone(), last_modified),
                    _ => last_modified,
                }),
                None => LastModified::False,
            };
        }
        Ok(())
    }

    #[expect(clippy::too_many_lines, reason = "one PHP method, kept in its order")]
    fn update(&mut self, response: &mut Response) -> Result<(), Throwable> {
        // if we have no embedded Response, do nothing
        if self.embedded_responses == 0 {
            return Ok(());
        }

        // Remove Etag since it cannot be merged from embedded responses.
        response.set_etag(None, false).map_err(foundation)?;

        // Fields like CDN-Cache-Control may be less restrictive than the Cache-Control of the main response, but not than
        // the embedded responses: check these before the main response is added.
        let restrict_targeted_fields =
            self.is_not_cacheable_response_embedded || *self.flag("private") == Some(true);

        self.add(response)?;

        // The final response varies on every header that one of the embedded responses varies on.
        if self.vary.iter().any(|(key, _)| key == b"*") {
            response.set_vary("*", true).map_err(foundation)?;
        } else {
            let own: Vec<Vec<u8>> = response
                .get_vary()
                .iter()
                .map(|name| name.as_bytes().to_ascii_lowercase())
                .collect();
            let missing: Vec<&[u8]> = self
                .vary
                .iter()
                .filter(|(key, _)| !own.contains(key))
                .map(|(_, name)| name.as_bytes())
                .collect();
            if !missing.is_empty() {
                let missing = PhpString::from(missing.join(&b", "[..]));
                response.set_vary(missing, false).map_err(foundation)?;
            }
        }

        response
            .headers_mut()
            .set(b"Age", self.age.to_string().as_str(), true)
            .map_err(foundation)?;

        if self.is_not_cacheable_response_embedded {
            response.set_last_modified(None).map_err(foundation)?;

            let value = if *self.flag("no-store") == Some(true) {
                "no-cache, no-store, must-revalidate"
            } else {
                "no-cache, must-revalidate"
            };
            response
                .headers_mut()
                .set(b"Cache-Control", value, true)
                .map_err(foundation)?;

            if restrict_targeted_fields {
                Self::restrict_targeted_fields(response)?;
            }
            return Ok(());
        }

        let last_modified = match &self.last_modified {
            LastModified::Date(date) => Some(date.clone()),
            _ => None,
        };
        response
            .set_last_modified(last_modified.as_ref())
            .map_err(foundation)?;

        let mut flags: Vec<&str> = FLAG_DIRECTIVES
            .iter()
            .zip(self.flag_directives)
            .filter(|(_, set)| *set == Some(true))
            .map(|(name, _)| *name)
            .collect();

        // $flags['no-cache'] = true: a key already set keeps its place.
        if flags.contains(&"must-revalidate") && !flags.contains(&"no-cache") {
            flags.push("no-cache");
        }

        response
            .headers_mut()
            .set(b"Cache-Control", flags.join(", ").as_str(), true)
            .map_err(foundation)?;

        let mut max_age = None;

        if let Age::Seconds(value) = self.max_age {
            let value = value.wrapping_add(self.age);
            max_age = Some(value);
            response
                .headers_mut()
                .add_cache_control_directive("max-age", Value::Int(value))
                .map_err(foundation)?;
        }

        if let Age::Seconds(value) = self.s_maxage {
            let s_maxage = value.wrapping_add(self.age);
            if max_age != Some(s_maxage) {
                response
                    .headers_mut()
                    .add_cache_control_directive("s-maxage", Value::Int(s_maxage))
                    .map_err(foundation)?;
            }
        }

        if self.expires
            && let Some(max_age) = max_age
        {
            let date = response.get_date().map_err(foundation)?;
            if let Some(date) = date {
                let expires = DateTimeImmutable::from_timestamp(
                    date.timestamp().wrapping_add(max_age),
                    date.microsecond(),
                    date.timezone(),
                );
                response.set_expires(Some(&expires)).map_err(foundation)?;
            }
        }

        if restrict_targeted_fields {
            Self::restrict_targeted_fields(response)?;
        }
        Ok(())
    }
}
