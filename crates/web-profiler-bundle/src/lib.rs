//! Port of symfony/web-profiler-bundle: the web debug toolbar, the
//! profiler's pages and their `Content-Security-Policy` nonces.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

pub mod csp;
pub mod dependency_injection;
pub mod event_listener;
pub mod profiler;
pub mod twig;
