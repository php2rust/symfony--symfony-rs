//! Port of Symfony\Component\Security\Http\AccessMap.php and
//! AccessMapInterface.php: the access control rules, as the attributes
//! (roles, expressions) and the channel of the first request matcher
//! that matches.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http AccessMap.php AccessMapInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::exception::Throwable;

/// What `getPatterns()` returns: the attributes and the channel
/// (`[null, null]` when no rule matches).
pub type Patterns = (Option<PhpArray>, Option<String>);

/// `interface AccessMapInterface`.
pub trait AccessMapInterface: Send + Sync {
    /// `getPatterns($request)`: the security attributes and the required
    /// channel of the first rule that matches.
    ///
    /// # Errors
    ///
    /// What a request matcher throws.
    fn get_patterns(&self, request: &RequestHandle) -> Result<Patterns, Throwable>;
}

/// One rule: `[$requestMatcher, $attributes, $channel]`.
type Rule = (
    Option<Arc<dyn RequestMatcherInterface>>,
    PhpArray,
    Option<String>,
);

/// `class AccessMap implements AccessMapInterface`.
#[derive(Default)]
pub struct AccessMap {
    map: Vec<Rule>,
}

impl AccessMap {
    /// `AccessMap::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Security\\Http\\AccessMap";

    /// `new AccessMap()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `add($requestMatcher, $attributes, $channel)`: the attributes to
    /// pass to the access decision manager (like roles), and the channel
    /// to enforce (`http`, `https`, or `None`).
    pub fn add(
        &mut self,
        request_matcher: Option<Arc<dyn RequestMatcherInterface>>,
        attributes: PhpArray,
        channel: Option<&str>,
    ) {
        self.map
            .push((request_matcher, attributes, channel.map(str::to_owned)));
    }
}

impl AccessMapInterface for AccessMap {
    fn get_patterns(&self, request: &RequestHandle) -> Result<Patterns, Throwable> {
        for (matcher, attributes, channel) in &self.map {
            let matches = match matcher {
                None => true,
                Some(matcher) => request.with_mut(|request| matcher.matches(request))?,
            };
            if matches {
                return Ok((Some(attributes.clone()), channel.clone()));
            }
        }

        Ok((None, None))
    }
}
