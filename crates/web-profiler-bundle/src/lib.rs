//! Port of symfony/web-profiler-bundle: the web debug toolbar, the
//! profiler's pages and their `Content-Security-Policy` nonces.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

// The compiled views name this crate's functions by their absolute path.
extern crate self as symfony_web_profiler_bundle;

pub mod controller;
pub mod csp;
pub mod dependency_injection;
pub mod event_listener;
pub mod profiler;
pub mod resources;
pub mod services;
pub mod twig;
pub mod views;
pub mod web_profiler_bundle;

pub use web_profiler_bundle::WebProfilerBundle;
